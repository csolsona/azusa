use azusa_core::anime::ListEntry;

#[derive(Clone, Copy, Default)]
pub struct SortOrder {
	pub column: SortColumn,
	pub descending: bool,
}

impl SortOrder {
	/// Entries without a value count as the lowest.
	pub fn sort(self, entries: &mut [&ListEntry]) {
		entries.sort_by(|a, b| {
			let ordering = match self.column {
				SortColumn::AnimeTitle => {
					let title_a = a.anime.title.romaji.to_lowercase();
					let title_b = b.anime.title.romaji.to_lowercase();
					title_a.cmp(&title_b)
				}
				SortColumn::Progress => a.progress.cmp(&b.progress),
				SortColumn::Score => {
					let score_a = a.score.unwrap_or(0.0);
					let score_b = b.score.unwrap_or(0.0);
					score_a.total_cmp(&score_b)
				}
				SortColumn::Type => a.anime.format.cmp(&b.anime.format),
				SortColumn::Season => {
					let season_a = (a.anime.season_year, a.anime.season);
					let season_b = (b.anime.season_year, b.anime.season);

					season_a.cmp(&season_b)
				}
				SortColumn::LastUpdated => a.updated_at.cmp(&b.updated_at),
			};

			if self.descending {
				ordering.reverse()
			} else {
				ordering
			}
		});
	}

	pub fn select(&mut self, column: SortColumn) {
		if column == self.column {
			self.descending = !self.descending;
		} else {
			self.column = column;
			self.descending = column.starts_descending();
		}
	}
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum SortColumn {
	#[default]
	AnimeTitle,
	Progress,
	Score,
	Type,
	Season,
	LastUpdated,
}

impl SortColumn {
	fn starts_descending(self) -> bool {
		match self {
			Self::AnimeTitle | Self::Type => false,
			Self::Progress | Self::Score | Self::Season | Self::LastUpdated => true,
		}
	}
}

#[cfg(test)]
mod tests {
	use azusa_core::anime::{AniListId, Anime, AnimeSeason, AnimeTitle, EntryStatus};

	use super::*;

	fn entry(season_year: Option<u32>, season: Option<AnimeSeason>) -> ListEntry {
		ListEntry {
			anime: Anime {
				anilist_id: AniListId(1),
				mal_id: None,
				title: AnimeTitle {
					romaji: String::new(),
					english: None,
					native: String::new(),
				},
				episodes: None,
				aired_episodes: None,
				duration: None,
				format: None,
				season,
				season_year,
				cover_url: None,
			},
			progress: 0,
			score: None,
			status: EntryStatus::Watching,
			updated_at: None,
		}
	}

	#[test]
	fn sorts_by_year_before_season() {
		let entries = [
			entry(Some(2027), Some(AnimeSeason::Winter)),
			entry(None, None),
			entry(Some(2026), Some(AnimeSeason::Fall)),
		];

		let mut sorted: Vec<&ListEntry> = entries.iter().collect();

		let order = SortOrder {
			column: SortColumn::Season,
			descending: false,
		};
		order.sort(&mut sorted);

		let season_years: Vec<Option<u32>> =
			sorted.iter().map(|entry| entry.anime.season_year).collect();

		assert_eq!(season_years, [None, Some(2026), Some(2027)]);
	}

	#[test]
	fn selecting_a_column_flips_or_resets_the_direction() {
		let mut order = SortOrder::default();

		order.select(SortColumn::AnimeTitle);
		assert!(order.descending);

		order.select(SortColumn::Score);
		assert!(order.column == SortColumn::Score);
		assert!(order.descending);

		order.select(SortColumn::Type);
		assert!(!order.descending);
	}
}
