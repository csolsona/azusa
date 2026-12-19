use serde::{Deserialize, Serialize};

use crate::{
	anime::{EntryStatus, MyAnimeListId},
	myanimelist::{Credentials, Error},
};

const API_URL: &str = "https://api.myanimelist.net/v2";

/// The logged-in `MyAnimeList` user.
#[derive(Serialize, Deserialize)]
pub struct User {
	pub name: String,
}

/// A `MyAnimeList` connection: the credentials plus the user they belong to.
#[derive(Serialize, Deserialize)]
pub struct Session {
	pub credentials: Credentials,
	pub user: User,
}

impl Session {
	/// Checks the credentials by fetching the user they belong to.
	///
	/// # Errors
	/// [`Error::Http`] if the request fails or `MyAnimeList` rejects the token.
	pub fn start(credentials: Credentials) -> Result<Self, Error> {
		let user = fetch_user(&credentials)?;
		Ok(Self { credentials, user })
	}

	/// Checks that `MyAnimeList` still accepts the credentials.
	///
	/// # Errors
	/// [`Error::Http`] if the request fails or `MyAnimeList` rejects the token.
	pub fn verify(&self) -> Result<(), Error> {
		fetch_user(&self.credentials).map(drop)
	}

	/// Sets the episodes watched and the status for an anime in the user's `MyAnimeList` list,
	/// adding the anime if it isn't there yet.
	///
	/// # Errors
	/// [`Error::Http`] if the request fails or `MyAnimeList` rejects it, for example an expired token.
	pub fn update_entry(
		&self,
		anime_id: MyAnimeListId,
		progress: u32,
		status: EntryStatus,
	) -> Result<(), Error> {
		let [status, is_rewatching] = status_fields(status);

		ureq::patch(format!("{API_URL}/anime/{}/my_list_status", anime_id.0))
			.header(
				"Authorization",
				format!("Bearer {}", self.credentials.access_token),
			)
			.send_form([
				("num_watched_episodes", progress.to_string().as_str()),
				status,
				is_rewatching,
			])?;

		Ok(())
	}
}

fn fetch_user(credentials: &Credentials) -> Result<User, Error> {
	let user = ureq::get(format!("{API_URL}/users/@me"))
		.header(
			"Authorization",
			format!("Bearer {}", credentials.access_token),
		)
		.call()?
		.body_mut()
		.read_json()?;

	Ok(user)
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
