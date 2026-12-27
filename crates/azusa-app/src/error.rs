use azusa_core::{anilist, myanimelist};

/// Errors the app shows to the user.
#[derive(Debug, thiserror::Error)]
pub enum Error {
	#[error("Sync failed: {0}")]
	AniListSync(#[source] anilist::Error),
	#[error("Progress update failed: {0}")]
	AniListProgressUpdate(#[source] anilist::Error),
	#[error("AniList session expired. Log out in Settings → Accounts and log in again")]
	AniListSessionExpired,
	#[error("AniList log out failed: {0}")]
	AniListLogOut(#[source] anilist::Error),
	#[error("MyAnimeList login failed: {0}")]
	MalLogin(#[source] myanimelist::Error),
	#[error("MyAnimeList sync failed: {0}")]
	MalSync(#[source] myanimelist::Error),
	#[error("MyAnimeList session expired. Reconnect it in Settings → Accounts")]
	MalSessionExpired,
	#[error("MyAnimeList disconnect failed: {0}")]
	MalDisconnect(#[source] myanimelist::Error),
}
