use std::{
	collections::HashMap,
	sync::{Arc, mpsc},
	time::Instant,
};

use azusa_core::{
	anilist::Session,
	anime::{AniListId, EntryStatus, ListEntry},
	library::{self, LocalEpisode, TitleAliases},
	myanimelist,
};
use eframe::egui;

use crate::{
	config::{AnimeListConfig, ProgressUpdate},
	error::Error,
	playback::{self, NowPlaying},
	sync::{ListSync, ProgressChange, SyncEvent, SyncFailure},
	task,
	ui::{
		anime_info,
		anime_list::{self, SortOrder},
		now_playing,
		sidebar::View,
		statusbar::Status,
	},
};

/// The logged in user. Contains their list and what they are watching.
pub struct Account {
	pub session: Arc<Session>,
	pub entries: Vec<ListEntry>,
	pub view: View,
	selected_status: EntryStatus,
	sort_order: SortOrder,
	search: String,
	pub sync: ListSync,
	/// Shown in settings; the session itself lives in the sync thread.
	pub mal: MalConnection,
	playback: mpsc::Receiver<Option<String>>,
	playing: Option<NowPlaying>,
}

impl Account {
	pub fn new(ctx: &egui::Context, session: Session, entries: Vec<ListEntry>) -> Self {
		let session = Arc::new(session);
		let mal_session = myanimelist::load_session()
			.inspect_err(|error| log::warn!("loading MyAnimeList session failed: {error}"))
			.ok()
			.flatten();

		let mal = mal_session
			.as_ref()
			.map(MalAccount::from)
			.map_or(MalConnection::Disconnected, MalConnection::Connected);

		let sync = ListSync::spawn(ctx, Arc::clone(&session), mal_session);

		Self {
			session,
			entries,
			view: View::AnimeList,
			selected_status: EntryStatus::Watching,
			sort_order: SortOrder::default(),
			search: String::new(),
			sync,
			mal,
			playback: playback::spawn_monitor(ctx),
			playing: None,
		}
	}

	pub fn poll_sync(&mut self) -> Option<SyncOutcome> {
		match self.sync.poll() {
			Some(SyncEvent::ProgressSaved(change)) => {
				let title = find_entry(&self.entries, change.anime_id)
					.map_or("Unknown title", |entry| &entry.anime.title.romaji)
					.to_owned();

				Some(SyncOutcome::Status(Status::ProgressUpdated {
					title,
					progress: change.progress,
				}))
			}
			Some(
				SyncEvent::ProgressFailed(SyncFailure { error, .. })
				| SyncEvent::Reloaded(Err(error)),
			) if error.is_unauthorized() => Some(SyncOutcome::Status(Status::Error(
				Error::AniListSessionExpired,
			))),
			Some(SyncEvent::ProgressFailed(SyncFailure { error, entries })) => {
				if let Some(entries) = entries {
					self.entries = entries;
				}
				Some(SyncOutcome::Status(Status::Error(
					Error::AniListProgressUpdate(error),
				)))
			}
			Some(SyncEvent::MalSynced(Ok(()))) => {
				if let MalConnection::Connected(mal) = &mut self.mal {
					mal.error = None;
				}
				None
			}
			Some(SyncEvent::MalSynced(Err(error))) => {
				let error = if error.is_unauthorized() {
					Error::MalSessionExpired
				} else {
					Error::MalSync(error)
				};

				if let MalConnection::Connected(mal) = &mut self.mal {
					mal.error = Some(error.to_string());
				}

				Some(SyncOutcome::Status(Status::Error(error)))
			}
			Some(SyncEvent::Reloaded(Ok(entries))) => {
				self.entries = entries;
				Some(SyncOutcome::ListsReloaded)
			}
			Some(SyncEvent::Reloaded(Err(error))) => Some(SyncOutcome::Status(Status::Error(
				Error::AniListSync(error),
			))),
			None => None,
		}
	}

	pub fn poll_playback(&mut self, progress_update: &ProgressUpdate, aliases: &TitleAliases) {
		if let Ok(file_name) = self.playback.try_recv() {
			if let ProgressUpdate::Auto(auto_update) = progress_update
				&& let Some(change) = self.finished_episode(auto_update.required_percent)
			{
				log::info!("auto progress update: {change:?}");
				self.set_progress(change);
			}

			match file_name.and_then(|name| library::match_file(&self.entries, aliases, &name)) {
				Some(file) => {
					self.playing = Some(NowPlaying {
						file,
						open: true,
						opened_at: Instant::now(),
					});
					self.view = View::NowPlaying;
				}
				None => {
					if let Some(playing) = &mut self.playing {
						playing.open = false;
					}
				}
			}
			log::info!("now playing: {:?}", self.playing);
		}
	}

	/// Opens the browser login and finishes it in a background thread.
	pub fn connect_mal(&mut self, ctx: &egui::Context) -> Result<(), myanimelist::Error> {
		let server = myanimelist::LoginServer::bind()?;
		ctx.open_url(egui::OpenUrl::new_tab(server.authorize_url()));

		self.mal = MalConnection::Connecting(task::spawn(ctx, move || {
			server
				.wait_for_credentials()
				.and_then(myanimelist::Session::start)
				.and_then(|session| {
					myanimelist::save_session(&session)?;
					Ok(session)
				})
		}));

		Ok(())
	}

	/// Hands a finished login to the sync thread.
	pub fn poll_mal_login(&mut self) -> Option<Status> {
		let MalConnection::Connecting(rx) = &self.mal else {
			return None;
		};

		let result = rx.try_recv().ok()?;

		match result {
			Ok(session) => {
				self.mal = MalConnection::Connected(MalAccount::from(&session));
				self.sync.set_mal(Some(session));
				None
			}
			Err(error) => {
				self.mal = MalConnection::Disconnected;
				Some(Status::Error(Error::MalLogin(error)))
			}
		}
	}

	pub fn disconnect_mal(&mut self) -> Result<(), myanimelist::Error> {
		myanimelist::delete_session()?;
		self.sync.set_mal(None);
		self.mal = MalConnection::Disconnected;
		Ok(())
	}

	fn set_progress(&mut self, change: ProgressChange) {
		let Some(entry) = self
			.entries
			.iter_mut()
			.find(|entry| entry.anime.anilist_id == change.anime_id)
		else {
			return;
		};

		let new_status = starts_watching(entry, change.progress).then_some(EntryStatus::Watching);

		if let Some(status) = new_status {
			entry.status = status;
		}

		entry.progress = change.progress;
		let mal_id = entry.anime.mal_id;
		self.sync.send(change, new_status, mal_id);
	}

	fn playing_entry(&self) -> Option<&ListEntry> {
		let playing = self.playing.as_ref()?;
		find_entry(&self.entries, playing.file.anime_id)
	}

	fn finished_episode(&self, required_percent: u8) -> Option<ProgressChange> {
		let playing = self.playing.as_ref().filter(|playing| playing.open)?;
		let entry = self.playing_entry()?;

		let episode_duration_minutes = entry.anime.duration;

		let should_update = playing.is_next_episode(entry.progress)
			&& playback::watched_enough(
				playing.opened_at.elapsed(),
				episode_duration_minutes,
				required_percent,
			);

		should_update.then_some(ProgressChange {
			anime_id: entry.anime.anilist_id,
			progress: playing.file.episode,
		})
	}

	pub fn anime_list_view(
		&mut self,
		ui: &mut egui::Ui,
		matched: Option<&HashMap<AniListId, Vec<LocalEpisode>>>,
		config: &AnimeListConfig,
	) {
		match anime_list::show(
			ui,
			&self.entries,
			&mut self.selected_status,
			&mut self.sort_order,
			&mut self.search,
			matched,
			config,
		) {
			Some(anime_list::Action::SetProgress(change)) => {
				self.set_progress(change);
			}
			Some(anime_list::Action::OpenAnimeInfo(anime_id)) => {
				self.view = View::AnimeInfo(anime_info::Page::new(anime_id));
			}
			None => (),
		}
	}

	pub fn now_playing_view(
		&mut self,
		ui: &mut egui::Ui,
		matched: Option<&HashMap<AniListId, Vec<LocalEpisode>>>,
		progress_update: &ProgressUpdate,
	) {
		let episodes = match (matched, &self.playing) {
			(Some(matched), Some(playing)) => matched
				.get(&playing.file.anime_id)
				.map_or(&[][..], Vec::as_slice),
			_ => &[],
		};

		let auto_update = matches!(progress_update, ProgressUpdate::Auto(_));

		if let Some(change) = now_playing::show(
			ui,
			self.playing.as_ref(),
			self.playing_entry(),
			episodes,
			auto_update,
		) {
			self.set_progress(change);
		}
	}
}

/// What the sync thread reported.
pub enum SyncOutcome {
	ListsReloaded,
	Status(Status),
}

/// Where the `MyAnimeList` connection stands.
pub enum MalConnection {
	Disconnected,
	Connecting(mpsc::Receiver<Result<myanimelist::Session, myanimelist::Error>>),
	Connected(MalAccount),
}

/// What the UI shows about the `MyAnimeList` connection.
pub struct MalAccount {
	pub name: String,
	/// Why the last check or update failed, if it did.
	pub error: Option<String>,
}

impl From<&myanimelist::Session> for MalAccount {
	fn from(session: &myanimelist::Session) -> Self {
		Self {
			name: session.user.name.clone(),
			error: None,
		}
	}
}

pub fn find_entry(entries: &[ListEntry], anime_id: AniListId) -> Option<&ListEntry> {
	entries
		.iter()
		.find(|entry| entry.anime.anilist_id == anime_id)
}

/// Whether this progress change means the user has started watching a planned anime.
fn starts_watching(entry: &ListEntry, progress: u32) -> bool {
	entry.status == EntryStatus::Planning
		&& entry.progress < progress
		&& entry.anime.episodes.is_none_or(|total| progress < total)
}

#[cfg(test)]
mod tests {
	use azusa_core::anime::{Anime, AnimeTitle};

	use super::*;

	fn entry(status: EntryStatus, progress: u32, episodes: Option<u32>) -> ListEntry {
		ListEntry {
			anime: Anime {
				anilist_id: AniListId(1),
				mal_id: None,
				title: AnimeTitle {
					romaji: String::new(),
					english: None,
					native: String::new(),
				},
				episodes,
				aired_episodes: None,
				duration: None,
				format: None,
				season: None,
				season_year: None,
				cover_url: None,
			},
			progress,
			score: None,
			status,
			updated_at: None,
		}
	}

	#[test]
	fn first_episode_starts_a_planned_anime() {
		let cases = [
			(entry(EntryStatus::Planning, 0, Some(12)), 1, true),
			(entry(EntryStatus::Planning, 0, Some(2)), 1, true),
			(entry(EntryStatus::Planning, 0, None), 1, true),
			(entry(EntryStatus::Planning, 0, Some(1)), 1, false),
			(entry(EntryStatus::Planning, 3, Some(12)), 2, false),
			(entry(EntryStatus::Paused, 3, Some(12)), 4, false),
		];

		for (entry, progress, expected) in cases {
			assert_eq!(starts_watching(&entry, progress), expected);
		}
	}
}
