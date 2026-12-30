use std::path::PathBuf;

use azusa_core::library::TitleAliases;
use serde::{Deserialize, Serialize};

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
	pub library: LibraryConfig,
	pub anime_list: AnimeListConfig,
	pub playback: PlaybackConfig,
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LibraryConfig {
	pub folders: Vec<PathBuf>,
	pub aliases: TitleAliases,
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AnimeListConfig {
	pub cover_preview: CoverPreview,
}

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub enum CoverPreview {
	Off,
	Small,
	#[default]
	Medium,
	Large,
	ExtraLarge,
}

impl CoverPreview {
	/// The width of the cover, or `None` when it is off.
	pub fn width(self) -> Option<f32> {
		match self {
			Self::Off => None,
			Self::Small => Some(140.0),
			Self::Medium => Some(170.0),
			Self::Large => Some(200.0),
			Self::ExtraLarge => Some(230.0),
		}
	}
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlaybackConfig {
	pub progress_update: ProgressUpdate,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub enum ProgressUpdate {
	Manual,
	Auto(AutoUpdateConfig),
}

impl Default for ProgressUpdate {
	fn default() -> Self {
		Self::Auto(AutoUpdateConfig::default())
	}
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoUpdateConfig {
	pub required_percent: u8,
}

impl Default for AutoUpdateConfig {
	fn default() -> Self {
		Self {
			required_percent: 50,
		}
	}
}
