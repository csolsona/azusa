use std::collections::HashMap;

use unicode_normalization::UnicodeNormalization;

use crate::{
	anime::{AniListId, ListEntry},
	library::{LocalEpisode, parse_filename},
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
	let parsed = parse_filename(file_name)?;

	let index = build_index(entries, aliases);
	let anime_id = find_anime(&index, &parsed.title)?;

	Some(MatchedFile {
		anime_id,
		episode: parsed.episode,
	})
}

/// Indexes the listed anime by their titles and the user's aliases.
fn build_index(entries: &[ListEntry], aliases: &TitleAliases) -> HashMap<String, TitleMatch> {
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

#[derive(Debug, PartialEq, Eq)]
enum TitleMatch {
	Unique(AniListId),
	Ambiguous(Vec<AniListId>),
}

/// Maps each normalized title to the anime that use it.
fn title_index(titles: &[AnimeTitles]) -> HashMap<String, TitleMatch> {
	let mut index = HashMap::new();

	for anime in titles {
		for title in &anime.titles {
			let normalized = normalize_title(title);

			if normalized.is_empty() {
				continue;
			}

			index
				.entry(normalized)
				.and_modify(|existing| match existing {
					// e.g. "K-ON!" and "K-ON!!" both normalize to "kon".
					TitleMatch::Unique(first) if *first != anime.id => {
						*existing = TitleMatch::Ambiguous(vec![*first, anime.id]);
					}
					TitleMatch::Ambiguous(ids) if !ids.contains(&anime.id) => ids.push(anime.id),
					_ => {}
				})
				.or_insert(TitleMatch::Unique(anime.id));
		}
	}

	index
}

/// Adds the user's aliases to the index, overriding any match by title, ambiguous ones included.
fn apply_aliases(index: &mut HashMap<String, TitleMatch>, aliases: &TitleAliases) {
	for (title, id) in aliases {
		index.insert(normalize_title(title), TitleMatch::Unique(*id));
	}
}

/// Returns the anime a title unambiguously belongs to.
fn find_anime(index: &HashMap<String, TitleMatch>, title: &str) -> Option<AniListId> {
	match index.get(&normalize_title(title)) {
		Some(TitleMatch::Unique(id)) => Some(*id),
		_ => None,
	}
}

/// Groups episodes by the anime they unambiguously match, dropping the rest.
fn match_episodes(
	index: &HashMap<String, TitleMatch>,
	episodes: Vec<LocalEpisode>,
) -> HashMap<AniListId, Vec<LocalEpisode>> {
	let mut episodes_by_anime: HashMap<AniListId, Vec<LocalEpisode>> = HashMap::new();

	for episode in episodes {
		let Some(id) = find_anime(index, &episode.parsed.title) else {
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
			index.get("koorinojouheki"),
			Some(&TitleMatch::Unique(AniListId(186_497)))
		);
		assert_eq!(
			index.get("therampartsofice"),
			Some(&TitleMatch::Unique(AniListId(186_497)))
		);
		assert_eq!(
			index.get("kamiinabotanyoerusugatawayurinohana"),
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

		assert_eq!(index.get("kon"), Some(&TitleMatch::Unique(AniListId(5680))));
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
			index.get("kon"),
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
			index.get("kon"),
			Some(&TitleMatch::Ambiguous(vec![
				AniListId(1),
				AniListId(2),
				AniListId(3)
			]))
		);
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
	fn alias_matches_unknown_title() {
		let mut index = HashMap::new();
		let aliases = TitleAliases::from([("Kamiina Botan".to_owned(), AniListId(187_869))]);

		apply_aliases(&mut index, &aliases);

		assert_eq!(
			index.get("kamiinabotan"),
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

		assert_eq!(index.get("kon"), Some(&TitleMatch::Unique(AniListId(5680))));
	}
}
