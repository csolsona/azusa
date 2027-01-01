use std::collections::HashMap;

use unicode_normalization::UnicodeNormalization;

use crate::{
	anime::{AniListId, ListEntry},
	library::{LocalEpisode, ParsedFile, parse},
};

/// File titles mapped by the user to the media id they belong to.
pub type TitleAliases = HashMap<String, AniListId>;

/// Groups downloaded episodes by the listed anime they match.
/// Unknown or ambiguous titles are dropped.
#[must_use]
pub fn match_library(
	entries: &[ListEntry],
	aliases: &TitleAliases,
	episodes: Vec<LocalEpisode>,
) -> HashMap<AniListId, Vec<LocalEpisode>> {
	let index = build_index(entries, aliases);

	match_episodes(&index, episodes)
}

/// The listed anime and episode a video file belongs to.
#[derive(Debug, PartialEq)]
pub struct MatchedFile {
	pub anime_id: AniListId,
	pub episode: u32,
}

/// Identifies a video file by its name.
/// Returns `None` for unparseable names and unknown or ambiguous titles.
#[must_use]
pub fn match_file(
	entries: &[ListEntry],
	aliases: &TitleAliases,
	file_name: &str,
) -> Option<MatchedFile> {
	let parsed = parse::parse_filename(file_name)?;

	let index = build_index(entries, aliases);
	let anime_id = find_anime(&index, &parsed)?;

	Some(MatchedFile {
		anime_id,
		episode: parsed.episode,
	})
}

/// Indexes the listed anime by their titles and the user's aliases.
fn build_index(entries: &[ListEntry], aliases: &TitleAliases) -> TitleIndex {
	let titles = anime_titles(entries);
	let mut index = title_index(&titles);
	apply_aliases(&mut index, aliases);
	index
}

/// An anime from the user's lists with the titles it can be matched by.
struct AnimeTitles<'a> {
	id: AniListId,
	titles: Vec<&'a str>,
}

/// Collects each listed anime's id with its titles.
fn anime_titles(entries: &[ListEntry]) -> Vec<AnimeTitles<'_>> {
	entries
		.iter()
		.map(|entry| {
			let title = &entry.anime.title;
			let titles = [
				Some(title.romaji.as_str()),
				title.english.as_deref(),
				Some(title.native.as_str()),
			]
			.into_iter()
			.flatten()
			.collect();

			AnimeTitles {
				id: entry.anime.anilist_id,
				titles,
			}
		})
		.collect()
}

/// A normalized title and its season, used to look up anime.
#[derive(Debug, PartialEq, Eq, Hash)]
struct TitleKey {
	name: String,
	season: u32,
}

impl TitleKey {
	fn new(name: &str, season: Option<u32>) -> Self {
		Self {
			name: normalize_title(name),
			season: season.unwrap_or(1),
		}
	}

	/// Creates the key for a title that may include its season (e.g. "Koori no Jouheki 2nd Season").
	fn from_title(title: &str) -> Self {
		match parse::split_season(title) {
			Some((name, season)) => Self::new(&name, Some(season)),
			None => Self::new(title, None),
		}
	}

	/// Creates the key for the part of a title before its subtitle (e.g. "Saijo no Osewa: Takane no…").
	///
	/// Returns `None` if the title has no subtitle.
	fn from_short_title(title: &str) -> Option<Self> {
		let (name, season) = match parse::split_season(title) {
			Some((name, season)) => (name, Some(season)),
			None => (title.to_owned(), None),
		};

		let (short, _) = name.split_once(": ")?;

		Some(Self::new(short, season))
	}
}

#[derive(Debug, PartialEq, Eq)]
enum TitleMatch {
	Unique(AniListId),
	Ambiguous(Vec<AniListId>),
}

/// Maps each title and season to the anime that use them.
type TitleIndex = HashMap<TitleKey, TitleMatch>;

/// Indexes each anime by its titles and their seasons.
fn title_index(titles: &[AnimeTitles]) -> TitleIndex {
	let mut index = HashMap::new();
	let mut short_index = HashMap::new();

	for anime in titles {
		for title in &anime.titles {
			let key = TitleKey::from_title(title);
			insert_key(&mut index, key, anime.id);

			if let Some(short_key) = TitleKey::from_short_title(title) {
				insert_key(&mut short_index, short_key, anime.id);
			}
		}
	}

	// Shortened titles never replace a full one
	for (key, title_match) in short_index {
		index.entry(key).or_insert(title_match);
	}

	index
}

/// Adds an anime to the index, marking the key as ambiguous if another anime already uses it.
fn insert_key(index: &mut TitleIndex, key: TitleKey, id: AniListId) {
	if key.name.is_empty() {
		return;
	}

	index
		.entry(key)
		.and_modify(|existing| match existing {
			// e.g. "K-ON!" and "K-ON!!" both normalize to "kon".
			TitleMatch::Unique(first) if *first != id => {
				*existing = TitleMatch::Ambiguous(vec![*first, id]);
			}
			TitleMatch::Ambiguous(ids) if !ids.contains(&id) => ids.push(id),
			_ => {}
		})
		.or_insert(TitleMatch::Unique(id));
}

/// Adds the user's aliases to the index, overriding any match by title, ambiguous ones included.
fn apply_aliases(index: &mut TitleIndex, aliases: &TitleAliases) {
	for (title, id) in aliases {
		index.insert(TitleKey::from_title(title), TitleMatch::Unique(*id));
	}
}

/// Returns the anime a title unambiguously belongs to.
fn find_anime(index: &TitleIndex, parsed: &ParsedFile) -> Option<AniListId> {
	match index.get(&TitleKey::new(&parsed.title, parsed.season)) {
		Some(TitleMatch::Unique(id)) => Some(*id),
		_ => None,
	}
}

/// Groups episodes by the anime they unambiguously match, dropping the rest.
fn match_episodes(
	index: &TitleIndex,
	episodes: Vec<LocalEpisode>,
) -> HashMap<AniListId, Vec<LocalEpisode>> {
	let mut episodes_by_anime: HashMap<AniListId, Vec<LocalEpisode>> = HashMap::new();

	for episode in episodes {
		let Some(id) = find_anime(index, &episode.parsed) else {
			continue;
		};

		episodes_by_anime.entry(id).or_default().push(episode);
	}

	episodes_by_anime
}

/// Normalizes a title for comparison: lowercases, unifies macron romanization, strips accents and keeps only alphanumeric characters.
fn normalize_title(title: &str) -> String {
	let lowercase = title.to_lowercase();
	let romanized = lowercase
		.replace(['ō', 'ô'], "ou")
		.replace(['ū', 'û'], "uu");
	romanized.nfkd().filter(|c| c.is_alphanumeric()).collect()
}

#[cfg(test)]
mod tests {
	use std::path::PathBuf;

	use crate::{
		anime::{Anime, AnimeTitle, EntryStatus},
		library::ParsedFile,
	};

	use super::*;

	#[test]
	fn normalizes_titles() {
		let cases = [
			("Koori no Jouheki", "koorinojouheki"),
			("Ichijouma Mankitsu-gurashi!", "ichijoumamankitsugurashi"),
			(
				"Class de 2-banme ni Kawaii Onnanoko to Tomodachi ni Natta",
				"classde2banmenikawaiionnanokototomodachininatta",
			),
			(
				"Anime: super complex, and_su-per.fun~Title!!",
				"animesupercomplexandsuperfuntitle",
			),
			("Pokémon", "pokemon"),
			("Kōkaku Kidōtai", "koukakukidoutai"),
			("ＡＢＣ", "abc"),
			("氷の城壁", "氷の城壁"),
			("!!!", ""),
		];

		for (title, normalized) in cases {
			assert_eq!(normalize_title(title), normalized, "case: {title}");
		}
	}

	#[test]
	fn number_in_title_is_not_a_season() {
		let title = "Slime Taoshite 300-nen, Shiranai Uchi ni Level MAX ni Nattemashita";

		assert_eq!(TitleKey::from_title(title), TitleKey::new(title, None));
	}

	#[test]
	fn indexes_every_title() {
		let index = title_index(&[
			AnimeTitles {
				id: AniListId(186_497),
				titles: vec!["Koori no Jouheki", "The Ramparts of Ice"],
			},
			AnimeTitles {
				id: AniListId(187_869),
				titles: vec!["Kamiina Botan, Yoeru Sugata wa Yuri no Hana"],
			},
		]);

		assert_eq!(
			index.get(&TitleKey::new("koorinojouheki", None)),
			Some(&TitleMatch::Unique(AniListId(186_497)))
		);
		assert_eq!(
			index.get(&TitleKey::new("therampartsofice", None)),
			Some(&TitleMatch::Unique(AniListId(186_497)))
		);
		assert_eq!(
			index.get(&TitleKey::new("kamiinabotanyoerusugatawayurinohana", None)),
			Some(&TitleMatch::Unique(AniListId(187_869)))
		);
		assert_eq!(index.len(), 3);
	}

	#[test]
	fn same_title_twice_keeps_its_id() {
		// K-ON! has identical romaji and english titles.
		let index = title_index(&[AnimeTitles {
			id: AniListId(5680),
			titles: vec!["K-ON!", "K-ON!"],
		}]);

		assert_eq!(
			index.get(&TitleKey::new("kon", None)),
			Some(&TitleMatch::Unique(AniListId(5680)))
		);
	}

	#[test]
	fn shared_title_is_ambiguous() {
		let index = title_index(&[
			AnimeTitles {
				id: AniListId(5680),
				titles: vec!["K-ON!"],
			},
			AnimeTitles {
				id: AniListId(7791),
				titles: vec!["K-ON!"],
			},
		]);

		assert_eq!(
			index.get(&TitleKey::new("kon", None)),
			Some(&TitleMatch::Ambiguous(vec![
				AniListId(5680),
				AniListId(7791)
			]))
		);
	}

	#[test]
	fn ambiguity_collects_every_candidate_once() {
		let index = title_index(&[
			AnimeTitles {
				id: AniListId(1),
				titles: vec!["K-ON!"],
			},
			AnimeTitles {
				id: AniListId(2),
				titles: vec!["K-ON!!", "K-ON!!"],
			},
			AnimeTitles {
				id: AniListId(3),
				titles: vec!["K-ON!!!"],
			},
		]);

		assert_eq!(
			index.get(&TitleKey::new("kon", None)),
			Some(&TitleMatch::Ambiguous(vec![
				AniListId(1),
				AniListId(2),
				AniListId(3)
			]))
		);
	}

	#[test]
	fn indexes_titles_without_their_subtitle() {
		let index = title_index(&[
			AnimeTitles {
				id: AniListId(1),
				titles: vec!["Uma Musume: Pretty Derby"],
			},
			AnimeTitles {
				id: AniListId(2),
				titles: vec!["Uma Musume: Pretty Derby Season 3"],
			},
			AnimeTitles {
				id: AniListId(3),
				titles: vec!["Sousou no Frieren"],
			},
			AnimeTitles {
				id: AniListId(4),
				titles: vec!["Sousou no Frieren: ●● no Mahou"],
			},
		]);

		let cases = [
			("Uma Musume", None, 1),
			("Uma Musume", Some(3), 2),
			("Sousou no Frieren", None, 3),
		];

		for (name, season, id) in cases {
			assert_eq!(
				index.get(&TitleKey::new(name, season)),
				Some(&TitleMatch::Unique(AniListId(id))),
				"case: {name} {season:?}"
			);
		}
	}

	#[test]
	fn groups_matched_episodes() {
		let index = title_index(&[
			AnimeTitles {
				id: AniListId(186_497),
				titles: vec!["Koori no Jouheki"],
			},
			AnimeTitles {
				id: AniListId(5680),
				titles: vec!["K-ON!"],
			},
			AnimeTitles {
				id: AniListId(7791),
				titles: vec!["K-ON!"],
			},
		]);

		let episode = |title: &str, number: u32| LocalEpisode {
			path: PathBuf::new(),
			parsed: ParsedFile {
				title: title.to_owned(),
				season: None,
				episode: number,
			},
		};
		let episodes = vec![
			episode("Koori no Jouheki", 1),
			episode("Koori no Jouheki", 2),
			episode("K-ON!", 1),
			episode("randomfile 8379234283019347971", 1),
		];

		let result = match_episodes(&index, episodes);

		assert_eq!(result.len(), 1);
		assert_eq!(result[&AniListId(186_497)].len(), 2);
	}

	fn entry_with(id: u32, title: AnimeTitle) -> ListEntry {
		ListEntry {
			anime: Anime {
				anilist_id: AniListId(id),
				mal_id: None,
				title,
				episodes: None,
				aired_episodes: None,
				duration: None,
				format: None,
				season: None,
				season_year: None,
				cover_url: None,
			},
			progress: 0,
			score: None,
			status: EntryStatus::Watching,
			updated_at: None,
		}
	}

	#[test]
	fn matches_file_to_listed_anime() {
		let entries = [entry_with(
			186_497,
			AnimeTitle {
				romaji: "Koori no Jouheki".to_owned(),
				english: None,
				native: "氷の城壁".to_owned(),
			},
		)];
		let file = "[Erai-raws] Koori no Jouheki - 06 [1080p][3722B06F].mkv";

		assert_eq!(
			match_file(&entries, &HashMap::new(), file),
			Some(MatchedFile {
				anime_id: AniListId(186_497),
				episode: 6
			})
		);
		assert_eq!(
			match_file(
				&entries,
				&HashMap::new(),
				"[Erai-raws] Other Anime - 06.mkv"
			),
			None
		);
	}

	#[test]
	fn matches_file_by_native_title() {
		let entries = [entry_with(
			187_869,
			AnimeTitle {
				romaji: "Kamiina Botan, Yoeru Sugata wa Yuri no Hana".to_owned(),
				english: None,
				native: "上伊那ぼたん、酔へる姿は百合の花".to_owned(),
			},
		)];
		let file = "上伊那ぼたん、酔へる姿は百合の花 - 07 (1080p).mkv";

		assert_eq!(
			match_file(&entries, &HashMap::new(), file),
			Some(MatchedFile {
				anime_id: AniListId(187_869),
				episode: 7
			})
		);
	}

	#[test]
	fn matches_file_to_its_season() {
		let entries = [
			entry_with(
				186_497,
				AnimeTitle {
					romaji: "Koori no Jouheki".to_owned(),
					english: None,
					native: "氷の城壁".to_owned(),
				},
			),
			entry_with(
				213_805,
				AnimeTitle {
					romaji: "Koori no Jouheki 2nd Season".to_owned(),
					english: None,
					native: "氷の城壁 第2期".to_owned(),
				},
			),
		];

		let cases = [
			("[Erai-raws] Koori no Jouheki - 01 [1080p].mkv", 186_497),
			(
				"[Erai-raws] Koori no Jouheki 2nd Season - 01 [1080p].mkv",
				213_805,
			),
			("[Erai-raws] Koori no Jouheki S2 - 01 [1080p].mkv", 213_805),
		];

		for (file, id) in cases {
			assert_eq!(
				match_file(&entries, &HashMap::new(), file),
				Some(MatchedFile {
					anime_id: AniListId(id),
					episode: 1
				}),
				"case: {file}"
			);
		}
	}

	#[test]
	fn alias_matches_unknown_title() {
		let mut index = HashMap::new();
		let aliases = TitleAliases::from([("Kamiina Botan".to_owned(), AniListId(187_869))]);

		apply_aliases(&mut index, &aliases);

		assert_eq!(
			index.get(&TitleKey::new("kamiinabotan", None)),
			Some(&TitleMatch::Unique(AniListId(187_869)))
		);
	}

	#[test]
	fn alias_overrides_ambiguous_title() {
		let mut index = title_index(&[
			AnimeTitles {
				id: AniListId(5680),
				titles: vec!["K-ON!"],
			},
			AnimeTitles {
				id: AniListId(7791),
				titles: vec!["K-ON!"],
			},
		]);

		let aliases = TitleAliases::from([("K-ON!".to_owned(), AniListId(5680))]);

		apply_aliases(&mut index, &aliases);

		assert_eq!(
			index.get(&TitleKey::new("kon", None)),
			Some(&TitleMatch::Unique(AniListId(5680)))
		);
	}
}
