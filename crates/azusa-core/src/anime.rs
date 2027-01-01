use serde::{Deserialize, Serialize};

#[derive(Clone, Debug)]
pub struct ListEntry {
	pub anime: Anime,
	pub progress: u32,
	pub score: Option<f64>,
	pub status: EntryStatus,
	pub updated_at: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EntryStatus {
	Watching,
	Completed,
	Paused,
	Dropped,
	Planning,
	Rewatching,
}

impl EntryStatus {
	pub const ALL: [Self; 6] = [
		Self::Watching,
		Self::Completed,
		Self::Paused,
		Self::Dropped,
		Self::Planning,
		Self::Rewatching,
	];
}

#[derive(Clone, Debug)]
pub struct Anime {
	pub anilist_id: AniListId,
	pub mal_id: Option<MyAnimeListId>,
	pub title: AnimeTitle,
	pub episodes: Option<u32>,
	// TODO: `None` when no upcoming episode is scheduled, usually because the anime has finished
	pub aired_episodes: Option<u32>,
	pub duration: Option<u32>,
	pub format: Option<AnimeFormat>,
	pub season: Option<AnimeSeason>,
	pub season_year: Option<u32>,
	pub cover_url: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AniListId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MyAnimeListId(pub u32);

#[derive(Clone, Debug)]
pub struct AnimeTitle {
	pub romaji: String,
	pub english: Option<String>,
	pub native: String,
}

// The anime table sorts by the order of these variants
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnimeFormat {
	Tv,
	TvShort,
	Movie,
	Special,
	Ova,
	Ona,
	Music,
	Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnimeSeason {
	Winter,
	Spring,
	Summer,
	Fall,
}
