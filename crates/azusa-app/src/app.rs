use std::{
	collections::HashMap,
	sync::{Arc, mpsc},
	time::Instant,
};

use azusa_core::{
	anilist::{self, AccessToken, Session},
	anime::{AniListId, EntryStatus, ListEntry},
	library::{self, LocalEpisode, TitleAliases},
	myanimelist,
};
use eframe::egui;

use crate::{
	config::{Config, ProgressUpdate},
	playback::{self, NowPlaying},
	sync::{ListSync, MalAccount, MalConnection, ProgressChange, SyncEvent, SyncFailure},
	ui::{
		anime_info, anime_list, now_playing,
		settings::{self, Settings},
		sidebar::{self, View},
		statusbar::{self, Status},
		style, toolbar,
	},
};

#[derive(Default)]
pub struct AzusaApp {
	auth: AuthState,
	/// Kept apart from `library` so the previous results stay visible while rescanning.
	scan: Option<mpsc::Receiver<Vec<LocalEpisode>>>,
	library: LibraryState,
	settings: Settings,
	config: Config,
	status: Option<Status>,
}

impl AzusaApp {
	pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
		let ctx = &cc.egui_ctx;
		let mut app = Self::default();

		if let Some(storage) = cc.storage
			&& let Some(config) = eframe::get_value(storage, eframe::APP_KEY)
		{
			app.config = config;
		}

		style::apply_default_styles(ctx);
		app.start_scan(ctx);

		match anilist::load_token() {
			Ok(Some(token)) => app.spawn_session(ctx, move || Ok(token)),
			Ok(None) => {}
			Err(err) => app.auth = AuthState::Failed(err),
		}
		app
	}

	fn set_status(&mut self, status: Status) {
		match &status {
			Status::Error(error) => log::warn!("{error}"),
			other => log::info!("{other:?}"),
		}
		self.status = Some(status);
	}

	/// Applies the results of background work to the app state.
	fn poll(&mut self, ctx: &egui::Context) {
		if let AuthState::Waiting(rx) = &self.auth
			&& let Ok(result) = rx.try_recv()
		{
			self.auth = match result {
				Ok((session, entries)) => AuthState::LoggedIn(Account::new(ctx, session, entries)),
				Err(err) => AuthState::Failed(err),
			};
		}

		if let Some(rx) = &self.scan
			&& let Ok(episodes) = rx.try_recv()
		{
			self.library = LibraryState::Scanned(episodes);
			self.scan = None;
		}

		if let AuthState::LoggedIn(account) = &mut self.auth
			&& let Some(outcome) = account.poll_sync()
		{
			match outcome {
				SyncOutcome::ListsReloaded => {
					self.start_scan(ctx);
					self.set_status(Status::Synced);
				}
				SyncOutcome::Status(status) => self.set_status(status),
			}
		}

		if let AuthState::LoggedIn(account) = &mut self.auth {
			account.poll_playback(
				&self.config.playback.progress_update,
				&self.config.library.aliases,
			);
		}

		if let AuthState::LoggedIn(account) = &mut self.auth
			&& let Some(status) = account.poll_mal_login()
		{
			self.set_status(status);
		}

		if let AuthState::LoggedIn(Account { entries, .. }) = &self.auth
			&& let LibraryState::Scanned(episodes) = &mut self.library
		{
			let episodes = std::mem::take(episodes);
			let matched = library::match_library(entries, &self.config.library.aliases, episodes);

			let total_episodes: usize = matched.values().map(Vec::len).sum();
			let total_anime: usize = matched.len();

			self.set_status(Status::Scanned {
				episodes: total_episodes,
			});

			log::info!("{total_episodes} episodes matched across {total_anime} anime");

			self.library = LibraryState::Matched(matched);
		}
	}

	/// Spawns the loopback server in a background thread and opens the browser.
	fn start_login(&mut self, ctx: &egui::Context) {
		let server = match anilist::LoginServer::bind() {
			Ok(server) => server,
			Err(err) => {
				self.auth = AuthState::Failed(err);
				return;
			}
		};

		ctx.open_url(egui::OpenUrl::new_tab(server.authorize_url()));

		self.spawn_session(ctx, move || server.wait_for_token());
	}

	/// Deletes the `AniList` session and goes back to the login screen.
	fn log_out(&mut self, ctx: &egui::Context) -> Result<(), anilist::Error> {
		anilist::delete_token()?;
		self.auth = AuthState::LoggedOut;
		// Rescan so a different account gets fresh matches
		self.start_scan(ctx);
		Ok(())
	}

	/// Fetches the session and lists in a background thread, using the token from `get_token`.
	fn spawn_session(
		&mut self,
		ctx: &egui::Context,
		get_token: impl FnOnce() -> Result<AccessToken, anilist::Error> + Send + 'static,
	) {
		self.auth = AuthState::Waiting(spawn_task(ctx, move || {
			get_token().and_then(Session::start).and_then(|session| {
				anilist::save_token(&session.token)?;

				let entries = session.anime_lists()?;

				Ok((session, entries))
			})
		}));
	}

	/// Shows the settings window and handles its actions. Returns true if the library folders changed.
	fn show_settings(&mut self, ui: &mut egui::Ui) -> bool {
		let (anilist_name, mal) = match &self.auth {
			AuthState::LoggedIn(account) => {
				(Some(account.session.user.name.as_str()), Some(&account.mal))
			}
			_ => (None, None),
		};

		let action = self.settings.show(ui, &mut self.config, anilist_name, mal);

		let AuthState::LoggedIn(account) = &mut self.auth else {
			return matches!(action, Some(settings::Action::FoldersChanged));
		};

		let result = match action {
			Some(settings::Action::FoldersChanged) => return true,
			Some(settings::Action::LogOutAniList) => self
				.log_out(ui.ctx())
				.map_err(|err| format!("AniList log out failed: {err}")),
			Some(settings::Action::ConnectMal) => account
				.connect_mal(ui.ctx())
				.map_err(|err| format!("MyAnimeList login failed: {err}")),
			Some(settings::Action::DisconnectMal) => account
				.disconnect_mal()
				.map_err(|err| format!("MyAnimeList disconnect failed: {err}")),
			None => Ok(()),
		};

		if let Err(message) = result {
			self.set_status(Status::Error(message));
		}
		false
	}

	/// Saves the config right away and rescans, so matches follow the new folders or aliases.
	fn library_config_changed(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
		if let Some(storage) = frame.storage_mut() {
			eframe::App::save(self, storage);
			storage.flush();
		}

		self.start_scan(ctx);
	}

	/// Scans the library folders in a background thread.
	fn start_scan(&mut self, ctx: &egui::Context) {
		self.set_status(Status::Scanning);

		let folders = self.config.library.folders.clone();

		self.scan = Some(spawn_task(ctx, move || {
			let mut episodes = Vec::new();

			for folder in &folders {
				match library::scan(folder) {
					Ok(found) => episodes.extend(found),
					Err(err) => log::warn!("skipping folder {}: {err}", folder.display()),
				}
			}

			episodes
		}));
	}
}

impl eframe::App for AzusaApp {
	fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
		self.poll(ui.ctx());

		let action = if let AuthState::LoggedIn(account) = &mut self.auth {
			let action = toolbar::show(ui, &account.session.user, &account.mal);

			statusbar::show(ui, self.status.as_ref());

			sidebar::show(ui, &mut account.view);

			action
		} else {
			None
		};

		match action {
			Some(toolbar::Action::Sync) => {
				if let AuthState::LoggedIn(account) = &self.auth {
					account.sync.reload();
					self.set_status(Status::Syncing);
				}
			}
			Some(toolbar::Action::Scan) => self.start_scan(ui.ctx()),
			Some(toolbar::Action::OpenSettings) => self.settings.open = true,
			Some(toolbar::Action::ManageAccounts) => self.settings.open_accounts(),
			None => {}
		}

		let list_open =
			matches!(&self.auth, AuthState::LoggedIn(account) if account.view == View::AnimeList);
		let margin = if list_open { 0 } else { 8 };
		let panel_frame = egui::Frame::central_panel(ui.style()).inner_margin(margin);

		let mut aliases_changed = false;

		egui::CentralPanel::default()
			.frame(panel_frame)
			.show(ui, |ui| match &mut self.auth {
				AuthState::LoggedOut => {
					if ui.button("AniList login").clicked() {
						self.start_login(ui.ctx());
					}
				}
				AuthState::Waiting(_) => {
					ui.horizontal(|ui| {
						ui.spinner();
						ui.label("Waiting for the browser…");
					});
				}
				AuthState::LoggedIn(account) => match &mut account.view {
					View::AnimeList => account.anime_list_view(ui, &self.library),
					View::NowPlaying => {
						account.now_playing_view(
							ui,
							&self.library,
							&self.config.playback.progress_update,
						);
					}
					View::AnimeInfo(page) => {
						let anime_id = page.anime_id;
						let entry = find_entry(&account.entries, anime_id);

						match anime_info::show(ui, page, entry, &self.config.library.aliases) {
							Some(anime_info::Action::Back) => account.view = View::AnimeList,
							Some(anime_info::Action::AddAlias(title)) => {
								self.config.library.aliases.insert(title, anime_id);
								aliases_changed = true;
							}
							Some(anime_info::Action::RemoveAlias(title)) => {
								self.config.library.aliases.remove(&title);
								aliases_changed = true;
							}
							None => {}
						}
					}
				},
				AuthState::Failed(err) => {
					ui.colored_label(ui.visuals().error_fg_color, err.to_string());
					if ui.button("Retry").clicked() {
						self.start_login(ui.ctx());
					}
				}
			});

		let folders_changed = self.show_settings(ui);

		if folders_changed || aliases_changed {
			self.library_config_changed(ui.ctx(), frame);
		}
	}

	fn save(&mut self, storage: &mut dyn eframe::Storage) {
		eframe::set_value(storage, eframe::APP_KEY, &self.config);
	}
}

#[derive(Default)]
enum AuthState {
	#[default]
	LoggedOut,
	Waiting(mpsc::Receiver<Result<(Session, Vec<ListEntry>), anilist::Error>>),
	LoggedIn(Account),
	Failed(anilist::Error),
}

#[derive(Default)]
enum LibraryState {
	#[default]
	NotScanned,
	Scanned(Vec<LocalEpisode>),
	Matched(HashMap<AniListId, Vec<LocalEpisode>>),
}

/// What the sync thread reported.
enum SyncOutcome {
	ListsReloaded,
	Status(Status),
}

struct Account {
	session: Arc<Session>,
	entries: Vec<ListEntry>,
	view: View,
	selected_status: EntryStatus,
	sync: ListSync,
	/// Shown in settings; the session itself lives in the sync thread.
	mal: MalConnection,
	playback: mpsc::Receiver<Option<String>>,
	playing: Option<NowPlaying>,
}

impl Account {
	fn new(ctx: &egui::Context, session: Session, entries: Vec<ListEntry>) -> Self {
		let session = Arc::new(session);
		let mal_session = myanimelist::load_session()
			.inspect_err(|err| log::warn!("loading MyAnimeList session failed: {err}"))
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
			sync,
			mal,
			playback: playback::spawn_monitor(ctx),
			playing: None,
		}
	}

	fn poll_sync(&mut self) -> Option<SyncOutcome> {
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
			Some(SyncEvent::ProgressFailed(SyncFailure { error, entries })) => {
				if let Some(entries) = entries {
					self.entries = entries;
				}
				Some(SyncOutcome::Status(Status::Error(format!(
					"Progress update failed: {error}"
				))))
			}
			Some(SyncEvent::MalSynced(Ok(()))) => {
				if let MalConnection::Connected(mal) = &mut self.mal {
					mal.error = None;
				}
				None
			}
			Some(SyncEvent::MalSynced(Err(error))) => {
				let unauthorized = error.is_unauthorized();
				let message = if unauthorized {
					"MyAnimeList session expired".to_owned()
				} else {
					error.to_string()
				};

				if let MalConnection::Connected(mal) = &mut self.mal {
					mal.error = Some(message.clone());
				}

				let status = if unauthorized {
					format!("{message}. Reconnect it in Settings → Accounts")
				} else {
					message
				};

				Some(SyncOutcome::Status(Status::Error(status)))
			}
			Some(SyncEvent::Reloaded(Ok(entries))) => {
				self.entries = entries;
				Some(SyncOutcome::ListsReloaded)
			}
			Some(SyncEvent::Reloaded(Err(error))) => Some(SyncOutcome::Status(Status::Error(
				format!("Sync failed: {error}"),
			))),
			None => None,
		}
	}

	fn poll_playback(&mut self, progress_update: &ProgressUpdate, aliases: &TitleAliases) {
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
	fn connect_mal(&mut self, ctx: &egui::Context) -> Result<(), myanimelist::Error> {
		let server = myanimelist::LoginServer::bind()?;
		ctx.open_url(egui::OpenUrl::new_tab(server.authorize_url()));

		self.mal = MalConnection::Connecting(spawn_task(ctx, move || {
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
	fn poll_mal_login(&mut self) -> Option<Status> {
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
			Err(err) => {
				self.mal = MalConnection::Disconnected;
				Some(Status::Error(format!("MyAnimeList login failed: {err}")))
			}
		}
	}

	fn disconnect_mal(&mut self) -> Result<(), myanimelist::Error> {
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

		entry.progress = change.progress;
		let mal_id = entry.anime.mal_id;
		self.sync.send(change, mal_id);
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

	fn anime_list_view(&mut self, ui: &mut egui::Ui, library: &LibraryState) {
		let matched = match library {
			LibraryState::Matched(matched) => Some(matched),
			_ => None,
		};

		match anime_list::show(ui, &self.entries, &mut self.selected_status, matched) {
			Some(anime_list::Action::SetProgress(change)) => {
				self.set_progress(change);
			}
			Some(anime_list::Action::OpenAnimeInfo(anime_id)) => {
				self.view = View::AnimeInfo(anime_info::Page::new(anime_id));
			}
			None => (),
		}
	}

	fn now_playing_view(
		&mut self,
		ui: &mut egui::Ui,
		library: &LibraryState,
		progress_update: &ProgressUpdate,
	) {
		let episodes = match (library, &self.playing) {
			(LibraryState::Matched(matched), Some(playing)) => matched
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

fn find_entry(entries: &[ListEntry], anime_id: AniListId) -> Option<&ListEntry> {
	entries
		.iter()
		.find(|entry| entry.anime.anilist_id == anime_id)
}

/// Runs `work` in a background thread and repaints the UI when its result is ready.
fn spawn_task<T: Send + 'static>(
	ctx: &egui::Context,
	work: impl FnOnce() -> T + Send + 'static,
) -> mpsc::Receiver<T> {
	let (tx, rx) = mpsc::channel();
	let ctx = ctx.clone();
	std::thread::spawn(move || {
		// The receiver is gone if the user left the screen that started the task.
		let _ = tx.send(work());
		ctx.request_repaint();
	});
	rx
}
