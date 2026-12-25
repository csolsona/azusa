use std::sync::{Arc, mpsc};

use azusa_core::{
	anilist,
	anime::{AniListId, EntryStatus, ListEntry, MyAnimeListId},
	myanimelist,
};
use eframe::egui;

/// Work queued for the sync thread.
enum Command {
	Progress {
		change: ProgressChange,
		mal_id: Option<MyAnimeListId>,
	},
	SetMal(Option<myanimelist::Session>),
	Reload,
}

/// A result sent back from the sync thread.
pub enum SyncEvent {
	ProgressSaved(ProgressChange),
	ProgressFailed(SyncFailure),
	/// The result of the last `MyAnimeList` update or check.
	MalSynced(Result<(), myanimelist::Error>),
	Reloaded(Result<Vec<ListEntry>, anilist::Error>),
}

/// A new progress value for a list entry, to be saved on `AniList`.
#[derive(Debug)]
pub struct ProgressChange {
	pub anime_id: AniListId,
	/// The total number of episodes watched
	pub progress: u32,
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

/// A failed progress update. Also contains the entries reloaded after it if the reload worked.
pub struct SyncFailure {
	pub error: anilist::Error,
	pub entries: Option<Vec<ListEntry>>,
}

/// Saves progress changes and reloads the entries in order from a background thread.
pub struct ListSync {
	tx: mpsc::Sender<Command>,
	event_rx: mpsc::Receiver<SyncEvent>,
}

impl ListSync {
	pub fn spawn(
		ctx: &egui::Context,
		session: Arc<anilist::Session>,
		mut mal: Option<myanimelist::Session>,
	) -> Self {
		let (tx, commands) = mpsc::channel::<Command>();
		let (event_tx, event_rx) = mpsc::channel();
		let ctx = ctx.clone();
		std::thread::spawn(move || {
			if let Some(mal_session) = &mut mal {
				let result = check_mal(mal_session);
				let _ = event_tx.send(SyncEvent::MalSynced(result));
				ctx.request_repaint();
			}

			for command in &commands {
				match command {
					Command::SetMal(session) => mal = session,
					Command::Reload => {
						let _ = event_tx.send(SyncEvent::Reloaded(session.anime_lists()));
						ctx.request_repaint();
					}
					Command::Progress { change, mal_id } => {
						match session.update_progress(change.anime_id, change.progress) {
							Ok(status) => {
								let progress = change.progress;
								let _ = event_tx.send(SyncEvent::ProgressSaved(change));
								ctx.request_repaint();

								if let (Some(mal_session), Some(mal_id)) = (&mut mal, mal_id) {
									let result = update_mal(mal_session, mal_id, progress, status);
									let _ = event_tx.send(SyncEvent::MalSynced(result));
									ctx.request_repaint();
								}
							}
							Err(error) => {
								// Drop pending changes so AniList history has no gaps.
								commands.try_iter().for_each(drop);
								let entries = session
									.anime_lists()
									.inspect_err(|err| log::warn!("reloading lists failed: {err}"))
									.ok();
								let _ = event_tx.send(SyncEvent::ProgressFailed(SyncFailure {
									error,
									entries,
								}));
								ctx.request_repaint();
							}
						}
					}
				}
			}
		});
		Self { tx, event_rx }
	}

	pub fn send(&self, change: ProgressChange, mal_id: Option<MyAnimeListId>) {
		let _ = self.tx.send(Command::Progress { change, mal_id });
	}

	/// Replaces the `MyAnimeList` session used for new updates; `None` stops mirroring.
	pub fn set_mal(&self, session: Option<myanimelist::Session>) {
		let _ = self.tx.send(Command::SetMal(session));
	}

	pub fn reload(&self) {
		let _ = self.tx.send(Command::Reload);
	}

	pub fn poll(&self) -> Option<SyncEvent> {
		self.event_rx.try_recv().ok()
	}
}

/// Refreshes the `MyAnimeList` token if it expires soon and stores the new one.
fn refresh_if_needed(session: &mut myanimelist::Session) {
	if !session.credentials.expires_soon() {
		return;
	}

	match session.credentials.refresh() {
		Ok(refreshed) => {
			session.credentials = refreshed;
			if let Err(err) = myanimelist::save_session(session) {
				log::warn!("saving MyAnimeList session failed: {err}");
			}
		}
		// The current token may still be valid. The next request will tell.
		Err(err) => log::warn!("refreshing MyAnimeList token failed: {err}"),
	}
}

/// Checks at startup that the `MyAnimeList` connection still works.
fn check_mal(session: &mut myanimelist::Session) -> Result<(), myanimelist::Error> {
	refresh_if_needed(session);
	session.verify()
}

/// Mirrors a saved progress change to `MyAnimeList`, refreshing the token first if needed.
fn update_mal(
	session: &mut myanimelist::Session,
	mal_id: MyAnimeListId,
	progress: u32,
	status: EntryStatus,
) -> Result<(), myanimelist::Error> {
	refresh_if_needed(session);

	session.update_entry(mal_id, progress, status)
}
