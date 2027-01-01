use anitomy_ng::{Element, ElementKind};

#[derive(PartialEq, Debug)]
pub struct ParsedFile {
	pub title: String,
	pub season: Option<u32>,
	pub episode: u32,
}

/// Extracts the title, season and episode number from an anime release filename.
///
/// Returns `None` if the title or episode number is missing or the episode isn't an integer.
#[must_use]
pub fn parse_filename(name: &str) -> Option<ParsedFile> {
	let parsed = anitomy_ng::parse(name, anitomy_ng::Options::default());

	let title = value_of(&parsed, ElementKind::Title)?;
	let season =
		value_of(&parsed, ElementKind::Season).and_then(|season| season.parse::<u32>().ok());
	let episode = value_of(&parsed, ElementKind::Episode)?
		.parse::<u32>()
		.ok()?;

	Some(ParsedFile {
		title,
		season,
		episode,
	})
}

/// Splits an anime title into its name and season number.
///
/// Returns `None` if the title doesn't include a season.
pub(super) fn split_season(title: &str) -> Option<(String, u32)> {
	let parsed = anitomy_ng::parse(title, anitomy_ng::Options::default());

	let name = value_of(&parsed, ElementKind::Title)?;
	let season = value_of(&parsed, ElementKind::Season)?
		.parse::<u32>()
		.ok()?;

	Some((name, season))
}

fn value_of(elements: &[Element], kind: ElementKind) -> Option<String> {
	elements
		.iter()
		.find(|element| element.kind == kind)
		.map(|element| element.value.clone())
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn accepts_single_episodes() {
		let cases = [
			(
				"[Erai-raws] Koori no Jouheki - 07 [1080p NF WEBRip HEVC AAC][MultiSub][F9D85957].mkv",
				"Koori no Jouheki",
				None,
				7,
			),
			(
				"[Erai-raws] Koori no Jouheki 2nd Season - 01 [1080p].mkv",
				"Koori no Jouheki",
				Some(2),
				1,
			),
			(
				"[Erai-raws] Class de 2-banme ni Kawaii Onnanoko to Tomodachi ni Natta - 09 [1080p CR WEBRip HEVC AAC][MultiSub][38FC8548].mkv",
				"Class de 2-banme ni Kawaii Onnanoko to Tomodachi ni Natta",
				None,
				9,
			),
			(
				"[Erai-raws] Kamiina Botan - 04 [1080p CR WEBRip HEVC AAC][MultiSub][35D64441].mkv",
				"Kamiina Botan",
				None,
				4,
			),
			(
				"[Erai-raws] slime300 S2 - 12 [1080p CR WEBRip HEVC EAC3][MultiSub][3C468894].mkv",
				"slime300",
				Some(2),
				12,
			),
			(
				"[Erai-raws] Koisuru Asteroid - 12 END [1080p][Multiple Subtitle].mkv",
				"Koisuru Asteroid",
				None,
				12,
			),
			(
				"[SubsPlease] Kimi ga Shinu made Koi wo Shitai - 05v2 (1080p) [27E5ACC1].mkv",
				"Kimi ga Shinu made Koi wo Shitai",
				None,
				5,
			),
		];

		for (name, title, season, episode) in cases {
			assert_eq!(
				parse_filename(name),
				Some(ParsedFile {
					title: title.into(),
					season,
					episode
				}),
				"case: {name}"
			);
		}
	}

	#[test]
	fn rejects_non_episode_files() {
		let cases = [
			"notes.txt",
			"[Erai-raws] Koisuru Asteroid - 06.5 [1080p][Multiple Subtitle].mkv",
		];

		for name in cases {
			assert_eq!(parse_filename(name), None, "case: {name}");
		}
	}
}
