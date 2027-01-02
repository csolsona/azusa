use std::num::TryFromIntError;

use crate::{
	anilist::api::{
		Media, MediaFormat, MediaList, MediaListGroup, MediaListStatus, MediaSeason, MediaStatus,
		MediaTitle,
	},
	anime::{
		AniListId, Anime, AnimeFormat, AnimeSeason, AnimeTitle, EntryStatus, ListEntry,
		MyAnimeListId,
	},
};

#[derive(Debug, thiserror::Error)]
pub enum InvalidEntry {
	#[error("entry has no media")]
	MissingMedia,
	#[error("entry has no status")]
	MissingStatus,
	#[error("invalid media id")]
	InvalidId(#[from] TryFromIntError),
}

pub(super) fn list_entries(groups: Vec<MediaListGroup>) -> Vec<ListEntry> {
	groups
		.into_iter()
		.filter(|group| group.is_custom_list != Some(true))
		.flat_map(|group| group.entries)
		.filter_map(|entry| {
			let id = entry.id;
			ListEntry::try_from(entry)
				.inspect_err(|error| log::warn!("Skipped list entry {id}: {error}"))
				.ok()
		})
		.collect()
}

impl TryFrom<MediaList> for ListEntry {
	type Error = InvalidEntry;

	fn try_from(entry: MediaList) -> Result<Self, Self::Error> {
		let anime = Anime::try_from(entry.media.ok_or(InvalidEntry::MissingMedia)?)?;

		let progress = entry
			.progress
			.and_then(|progress| u32::try_from(progress).ok())
			.unwrap_or(0);

		let status = entry
			.status
			.map(EntryStatus::from)
			.ok_or(InvalidEntry::MissingStatus)?;

		let updated_at = entry
			.updated_at
			// AniList sends 0 when it has no update date.
			.filter(|&updated_at| updated_at > 0)
			.map(i64::from);

		Ok(Self {
			anime,
			progress,
			score: entry.score,
			status,
			updated_at,
		})
	}
}

impl From<MediaListStatus> for EntryStatus {
	fn from(status: MediaListStatus) -> Self {
		match status {
			MediaListStatus::Current => Self::Watching,
			MediaListStatus::Completed => Self::Completed,
			MediaListStatus::Paused => Self::Paused,
			MediaListStatus::Dropped => Self::Dropped,
			MediaListStatus::Planning => Self::Planning,
			MediaListStatus::Repeating => Self::Rewatching,
		}
	}
}

impl From<EntryStatus> for MediaListStatus {
	fn from(status: EntryStatus) -> Self {
		match status {
			EntryStatus::Watching => Self::Current,
			EntryStatus::Completed => Self::Completed,
			EntryStatus::Paused => Self::Paused,
			EntryStatus::Dropped => Self::Dropped,
			EntryStatus::Planning => Self::Planning,
			EntryStatus::Rewatching => Self::Repeating,
		}
	}
}

impl TryFrom<Media> for Anime {
	type Error = TryFromIntError;

	fn try_from(media: Media) -> Result<Self, Self::Error> {
		let anilist_id = AniListId(u32::try_from(media.id)?);
		let mal_id = media
			.id_mal
			.and_then(|id| u32::try_from(id).ok())
			.map(MyAnimeListId);

		let title = AnimeTitle::from(media.title.unwrap_or_default());

		let episodes = media
			.episodes
			.filter(|&episodes| episodes > 0)
			.and_then(|episodes| u32::try_from(episodes).ok());

		let aired_episodes = if media.status == Some(MediaStatus::NotYetReleased) {
			Some(0)
		} else {
			media
				.next_airing_episode
				.and_then(|next| u32::try_from(next.episode).ok())
				.map(|next_episode| next_episode.saturating_sub(1))
		};

		let duration = media
			.duration
			.and_then(|duration| u32::try_from(duration).ok());

		let format = media.format.map(AnimeFormat::from);

		let season = media.season.map(AnimeSeason::from);

		let season_year = media.season_year.and_then(|year| u32::try_from(year).ok());

		let cover_url = media.cover_image.and_then(|cover_image| cover_image.large);

		Ok(Self {
			anilist_id,
			mal_id,
			title,
			episodes,
			aired_episodes,
			duration,
			format,
			season,
			season_year,
			cover_url,
		})
	}
}

impl From<MediaTitle> for AnimeTitle {
	fn from(title: MediaTitle) -> Self {
		let romaji = title
			.romaji
			.or_else(|| title.english.clone())
			.or_else(|| title.native.clone())
			.unwrap_or_else(|| "Unknown title".to_owned());
		let native = title.native.unwrap_or_else(|| romaji.clone());
		let english = title.english;

		Self {
			romaji,
			english,
			native,
		}
	}
}

impl From<MediaFormat> for AnimeFormat {
	fn from(format: MediaFormat) -> Self {
		match format {
			MediaFormat::Tv => Self::Tv,
			MediaFormat::TvShort => Self::TvShort,
			MediaFormat::Movie => Self::Movie,
			MediaFormat::Special => Self::Special,
			MediaFormat::Ova => Self::Ova,
			MediaFormat::Ona => Self::Ona,
			MediaFormat::Music => Self::Music,
			MediaFormat::Other => Self::Other,
		}
	}
}

impl From<MediaSeason> for AnimeSeason {
	fn from(season: MediaSeason) -> Self {
		match season {
			MediaSeason::Winter => Self::Winter,
			MediaSeason::Spring => Self::Spring,
			MediaSeason::Summer => Self::Summer,
			MediaSeason::Fall => Self::Fall,
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn romaji_falls_back_to_english() {
		let title = AnimeTitle::from(MediaTitle {
			romaji: None,
			english: Some("Bocchi the Rock!".to_owned()),
			native: None,
		});

		assert_eq!(title.romaji, "Bocchi the Rock!");
		assert_eq!(title.english.as_deref(), Some("Bocchi the Rock!"));
		assert_eq!(title.native, "Bocchi the Rock!");
	}

	#[test]
	fn all_titles_missing() {
		let title = AnimeTitle::from(MediaTitle::default());

		assert_eq!(title.romaji, "Unknown title");
		assert_eq!(title.english, None);
		assert_eq!(title.native, "Unknown title");
	}
}
