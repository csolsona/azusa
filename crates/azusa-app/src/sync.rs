use std::sync::{Arc, mpsc};

use azusa_core::{
	anilist::{self, Session},
	anime::{AniListId, EntryStatus, ListEntry, MyAnimeListId},
	myanimelist::{self, Credentials},
};
use eframe::egui;

/// Work queued for the sync thread.
enum Command {
	Progress(ProgressChange, Option<MyAnimeListId>),
	Reload,
}

/// A result sent back from the sync thread.
pub enum SyncEvent {
	ProgressSaved(ProgressChange),
	ProgressFailed(SyncFailure),
	Reloaded(Result<Vec<ListEntry>, anilist::Error>),
}

/// A new progress value for a list entry, to be saved on `AniList`.
#[derive(Debug)]
pub struct ProgressChange {
	pub anime_id: AniListId,
	/// The total number of episodes watched
	pub progress: u32,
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
	pub fn spawn(ctx: &egui::Context, session: Arc<Session>, mut mal: Option<Credentials>) -> Self {
		let (tx, commands) = mpsc::channel::<Command>();
		let (event_tx, event_rx) = mpsc::channel();
		let ctx = ctx.clone();
		std::thread::spawn(move || {
			for command in &commands {
				match command {
					Command::Reload => {
						let _ = event_tx.send(SyncEvent::Reloaded(session.anime_lists()));
						ctx.request_repaint();
					}
					Command::Progress(change, mal_id) => {
						match session.update_progress(change.anime_id, change.progress) {
							Ok(status) => {
								if let (Some(credentials), Some(mal_id)) = (&mut mal, mal_id) {
									update_mal(credentials, mal_id, change.progress, status);
								}

								let _ = event_tx.send(SyncEvent::ProgressSaved(change));
								ctx.request_repaint();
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
		let _ = self.tx.send(Command::Progress(change, mal_id));
	}

	pub fn reload(&self) {
		let _ = self.tx.send(Command::Reload);
	}

	pub fn poll(&self) -> Option<SyncEvent> {
		self.event_rx.try_recv().ok()
	}
}

/// Mirrors a saved progress change to `MyAnimeList`, refreshing the token first if needed.
fn update_mal(
	credentials: &mut Credentials,
	mal_id: MyAnimeListId,
	progress: u32,
	status: EntryStatus,
) {
	if credentials.expires_soon() {
		match credentials.refresh() {
			Ok(refreshed) => {
				*credentials = refreshed;
				if let Err(err) = myanimelist::save_credentials(credentials) {
					log::warn!("saving MyAnimeList credentials failed: {err}");
				}
			}
			// The current token may still be valid; the update below will tell.
			Err(err) => log::warn!("refreshing MyAnimeList token failed: {err}"),
		}
	}

	if let Err(err) = myanimelist::update_entry(credentials, mal_id, progress, status) {
		log::warn!("MyAnimeList update failed: {err}");
	}
}
