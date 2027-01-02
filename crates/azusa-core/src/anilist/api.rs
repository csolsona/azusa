//! `AniList` GraphQL API client.

use cynic::{MutationBuilder, QueryBuilder};

use crate::{
	anilist::{AccessToken, Error, convert::list_entries, schema},
	anime::{AniListId, EntryStatus, ListEntry},
};

const API_URL: &str = "https://graphql.anilist.co";

#[derive(cynic::QueryFragment)]
#[cynic(graphql_type = "Query")]
struct ViewerQuery {
	#[cynic(rename = "Viewer")]
	viewer: Option<User>,
}

/// The authenticated `AniList` user.
#[derive(cynic::QueryFragment)]
#[cynic(graphql_type = "User")]
pub struct User {
	pub id: i32,
	pub name: String,
}

#[derive(cynic::QueryFragment)]
#[cynic(graphql_type = "Query", variables = "MediaListCollectionArguments")]
struct MediaListCollectionQuery {
	#[arguments(userId: $user_id, type: ANIME)]
	#[cynic(rename = "MediaListCollection")]
	media_list_collection: Option<MediaListCollection>,
}

#[derive(cynic::QueryVariables)]
struct MediaListCollectionArguments {
	user_id: i32,
}

#[derive(cynic::QueryFragment)]
#[cynic(graphql_type = "MediaListCollection")]
struct MediaListCollection {
	#[cynic(flatten)]
	lists: Vec<MediaListGroup>,
}

#[derive(cynic::QueryFragment)]
#[cynic(graphql_type = "MediaListGroup")]
pub struct MediaListGroup {
	#[cynic(flatten)]
	pub entries: Vec<MediaList>,
	pub is_custom_list: Option<bool>,
}

#[derive(cynic::QueryFragment)]
#[cynic(graphql_type = "MediaList")]
pub struct MediaList {
	pub id: i32,
	pub media: Option<Media>,
	pub score: Option<f64>,
	pub progress: Option<i32>,
	pub private: Option<bool>,
	pub status: Option<MediaListStatus>,
	pub updated_at: Option<i32>,
}

#[derive(cynic::QueryFragment)]
#[cynic(graphql_type = "Media")]
pub struct Media {
	pub id: i32,
	pub id_mal: Option<i32>,
	pub title: Option<MediaTitle>,
	pub episodes: Option<i32>,
	pub next_airing_episode: Option<NextAiringEpisode>,
	pub status: Option<MediaStatus>,
	pub duration: Option<i32>,
	pub format: Option<MediaFormat>,
	pub season: Option<MediaSeason>,
	pub season_year: Option<i32>,
	pub cover_image: Option<MediaCoverImage>,
}

#[derive(cynic::Enum, Clone, Copy, Debug)]
#[cynic(non_exhaustive)]
pub enum MediaFormat {
	Tv,
	TvShort,
	Movie,
	Special,
	Ova,
	Ona,
	Music,
	#[cynic(fallback)]
	Other,
}

#[derive(cynic::Enum, Clone, Copy, Debug, PartialEq, Eq)]
#[cynic(non_exhaustive)]
pub enum MediaStatus {
	NotYetReleased,
	#[cynic(fallback)]
	Other,
}

#[derive(cynic::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaListStatus {
	Current,
	Completed,
	Paused,
	Dropped,
	Planning,
	Repeating,
}

#[derive(cynic::QueryFragment)]
#[cynic(graphql_type = "MediaCoverImage")]
pub struct MediaCoverImage {
	pub large: Option<String>,
}

#[derive(cynic::QueryFragment)]
#[cynic(graphql_type = "AiringSchedule")]
pub struct NextAiringEpisode {
	pub episode: i32,
}

#[derive(cynic::QueryFragment, Default)]
#[cynic(graphql_type = "MediaTitle")]
pub struct MediaTitle {
	pub romaji: Option<String>,
	pub english: Option<String>,
	pub native: Option<String>,
}

#[derive(cynic::Enum, Clone, Copy, Debug)]
pub enum MediaSeason {
	Winter,
	Spring,
	Summer,
	Fall,
}

#[derive(cynic::QueryFragment)]
#[cynic(graphql_type = "Mutation", variables = "SaveProgressArguments")]
struct SaveProgressMutation {
	#[arguments(mediaId: $media_id, progress: $progress, status: $status)]
	#[cynic(rename = "SaveMediaListEntry")]
	save_media_list_entry: Option<SavedEntry>,
}

#[derive(cynic::QueryVariables)]
struct SaveProgressArguments {
	media_id: i32,
	progress: i32,
	#[cynic(skip_serializing_if = "Option::is_none")]
	status: Option<MediaListStatus>,
}

#[derive(cynic::QueryFragment)]
#[cynic(graphql_type = "MediaList")]
struct SavedEntry {
	status: Option<MediaListStatus>,
}

/// A logged-in `AniList` session: the token plus the user it belongs to.
pub struct Session {
	pub token: AccessToken,
	pub user: User,
}

impl Session {
	/// Validates the token by fetching the user it belongs to.
	///
	/// # Errors
	/// [`Error::Http`] if the request fails.
	/// [`Error::GraphQl`] if `AniList` rejects it, for example an expired token.
	/// [`Error::MissingData`] if the response has no user.
	pub fn start(token: AccessToken) -> Result<Self, Error> {
		let user = send(&token, ViewerQuery::build(()))?
			.viewer
			.ok_or(Error::MissingData)?;

		Ok(Self { token, user })
	}

	/// Fetches the user's anime list, skipping custom lists and invalid entries.
	///
	/// # Errors
	/// [`Error::Http`] if the request fails.
	/// [`Error::GraphQl`] if `AniList` rejects it, for example an expired token.
	/// [`Error::MissingData`] if the response has no lists.
	pub fn anime_lists(&self) -> Result<Vec<ListEntry>, Error> {
		let operation = MediaListCollectionQuery::build(MediaListCollectionArguments {
			user_id: self.user.id,
		});

		send(&self.token, operation)?
			.media_list_collection
			.map(|collection| list_entries(collection.lists))
			.ok_or(Error::MissingData)
	}

	/// Sets the episode progress of a list entry, and its status if one is given.
	/// Returns the entry's status after the save, which `AniList` may change (e.g. to Completed on the last episode).
	///
	/// # Errors
	/// [`Error::Http`] if the request fails.
	/// [`Error::GraphQl`] if `AniList` rejects it, for example an expired token.
	/// [`Error::MissingData`] if the response has no entry or status.
	pub fn update_progress(
		&self,
		anime_id: AniListId,
		progress: u32,
		status: Option<EntryStatus>,
	) -> Result<EntryStatus, Error> {
		let operation = SaveProgressMutation::build(SaveProgressArguments {
			media_id: anime_id.0.cast_signed(),
			progress: progress.cast_signed(),
			status: status.map(MediaListStatus::from),
		});

		send(&self.token, operation)?
			.save_media_list_entry
			.and_then(|entry| entry.status)
			.map(EntryStatus::from)
			.ok_or(Error::MissingData)
	}
}

fn send<T, V>(token: &AccessToken, operation: cynic::Operation<T, V>) -> Result<T, Error>
where
	T: cynic::serde::de::DeserializeOwned,
	V: cynic::serde::Serialize,
{
	let response: cynic::GraphQlResponse<T> = ureq::post(API_URL)
		.config()
		.http_status_as_error(false)
		.build()
		.header("Authorization", format!("Bearer {}", token.0))
		.header("Accept", "application/json")
		.send_json(operation)?
		.body_mut()
		.read_json()?;

	if let Some(errors) = response.errors {
		return Err(Error::GraphQl(errors));
	}

	response.data.ok_or(Error::MissingData)
}
