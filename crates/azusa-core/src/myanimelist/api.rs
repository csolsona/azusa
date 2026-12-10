use crate::{
	anime::{EntryStatus, MyAnimeListId},
	myanimelist::{Credentials, Error},
};

/// Sets the episodes watched and the status for an anime in the user's `MyAnimeList` list,
/// adding the anime if it isn't there yet.
///
/// # Errors
/// [`Error::Http`] if the request fails or `MyAnimeList` rejects it, for example an expired token.
pub fn update_entry(
	credentials: &Credentials,
	anime_id: MyAnimeListId,
	progress: u32,
	status: EntryStatus,
) -> Result<(), Error> {
	let [status, is_rewatching] = status_fields(status);

	ureq::patch(format!(
		"https://api.myanimelist.net/v2/anime/{}/my_list_status",
		anime_id.0,
	))
	.header(
		"Authorization",
		format!("Bearer {}", credentials.access_token),
	)
	.send_form([
		("num_watched_episodes", progress.to_string().as_str()),
		status,
		is_rewatching,
	])?;

	Ok(())
}

fn status_fields(status: EntryStatus) -> [(&'static str, &'static str); 2] {
	match status {
		EntryStatus::Watching => [("status", "watching"), ("is_rewatching", "false")],
		EntryStatus::Completed => [("status", "completed"), ("is_rewatching", "false")],
		EntryStatus::Paused => [("status", "on_hold"), ("is_rewatching", "false")],
		EntryStatus::Dropped => [("status", "dropped"), ("is_rewatching", "false")],
		EntryStatus::Planning => [("status", "plan_to_watch"), ("is_rewatching", "false")],
		EntryStatus::Rewatching => [("status", "watching"), ("is_rewatching", "true")],
	}
}
