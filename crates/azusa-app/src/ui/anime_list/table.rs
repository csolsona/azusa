use std::collections::HashMap;

use azusa_core::{
	anime::{AniListId, AnimeFormat, AnimeSeason, ListEntry},
	library::LocalEpisode,
};
use eframe::egui;
use egui_extras::{Column, TableBuilder, TableRow};

use crate::sync::ProgressChange;

const EDGE_MARGIN: f32 = 8.0;

pub enum Action {
	SetProgress(ProgressChange),
	OpenAnimeInfo(AniListId),
}

pub fn show(
	ui: &mut egui::Ui,
	entries: &[&ListEntry],
	matched: Option<&HashMap<AniListId, Vec<LocalEpisode>>>,
) -> Option<Action> {
	let mut action = None;

	egui::ScrollArea::horizontal().show(ui, |ui| {
		TableBuilder::new(ui)
			.striped(true)
			.auto_shrink(false)
			.sense(egui::Sense::click())
			.cell_layout(egui::Layout::left_to_right(egui::Align::Center))
			.column(Column::exact(360.0))
			.column(Column::exact(205.0))
			.column(Column::exact(50.0))
			.column(Column::exact(60.0))
			.column(Column::exact(100.0))
			.column(Column::exact(100.0))
			.header(22.0, header_row)
			.body(|body| {
				body.rows(20.0, entries.len(), |row| {
					let entry = entries[row.index()];
					if let Some(row_action) = entry_row(row, entry, matched) {
						action = Some(row_action);
					}
				});
			});
	});

	action
}

fn header_row(mut header: TableRow<'_, '_>) {
	header.col(|ui| {
		ui.add_space(EDGE_MARGIN);
		ui.strong("Anime title");
	});
	header.col(|ui| {
		ui.centered_and_justified(|ui| {
			ui.strong("Progress");
		});
	});
	header.col(|ui| {
		ui.centered_and_justified(|ui| {
			ui.strong("Score");
		});
	});
	header.col(|ui| {
		ui.centered_and_justified(|ui| {
			ui.strong("Type");
		});
	});
	header.col(|ui| {
		ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
			ui.strong("Season");
		});
	});
	header.col(|ui| {
		ui.centered_and_justified(|ui| {
			ui.strong("Last updated");
		});
	});
}

fn entry_row(
	mut row: TableRow<'_, '_>,
	entry: &ListEntry,
	matched: Option<&HashMap<AniListId, Vec<LocalEpisode>>>,
) -> Option<Action> {
	let mut action = None;

	let title = &entry.anime.title.romaji;

	let score = entry
		.score
		.filter(|&score| score > 0.0)
		.map_or_else(|| "-".to_owned(), |score| score.to_string());

	let format = entry
		.anime
		.format
		.map_or_else(|| "-", |format| format_label(format));

	let season = entry
		.anime
		.season
		.map_or_else(|| "?", |season| season_label(season));

	let season_year = entry
		.anime
		.season_year
		.map_or_else(|| "?".to_owned(), |season_year| season_year.to_string());

	let updated_at = entry
		.updated_at
		.map_or_else(|| "?".to_owned(), updated_label);

	let local_episodes: &[LocalEpisode] = matched
		.and_then(|matched| matched.get(&entry.anime.anilist_id))
		.map(Vec::as_slice)
		.unwrap_or_default();

	// Title
	row.col(|ui| {
		ui.add_space(EDGE_MARGIN);
		ui.label(title);
	});

	// Progress
	row.col(|ui| {
		action = progress_cell(
			ui,
			entry.anime.anilist_id,
			entry.progress,
			entry.anime.episodes,
			local_episodes,
		)
		.map(Action::SetProgress);
	});

	// Score
	row.col(|ui| {
		ui.centered_and_justified(|ui| {
			ui.label(score);
		});
	});

	// Type
	row.col(|ui| {
		ui.centered_and_justified(|ui| {
			ui.label(format);
		});
	});

	// Season
	row.col(|ui| {
		ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
			ui.label(format!("{season} {season_year}"));
		});
	});

	// Last updated
	row.col(|ui| {
		ui.centered_and_justified(|ui| {
			ui.label(updated_at);
		});
	});

	if row.response().double_clicked() {
		action = Some(Action::OpenAnimeInfo(entry.anime.anilist_id));
	}

	row.response().context_menu(|ui| {
		if let Some(menu_action) = context_menu(ui, entry, local_episodes) {
			action = Some(menu_action);
		}
	});

	action
}

/// The row's right-click menu.
fn context_menu(
	ui: &mut egui::Ui,
	entry: &ListEntry,
	local_episodes: &[LocalEpisode],
) -> Option<Action> {
	let mut action = None;

	if ui.button("Anime info").clicked() {
		action = Some(Action::OpenAnimeInfo(entry.anime.anilist_id));
		ui.close();
	}

	ui.separator();

	let next = entry
		.anime
		.episodes
		.is_none_or(|total| entry.progress < total)
		.then_some(entry.progress + 1);
	let last_watched = (entry.progress > 0).then_some(entry.progress);

	if let Some(number) = next {
		play_button(ui, "Play next episode", number, local_episodes);
	}
	if let Some(number) = last_watched {
		play_button(ui, "Play last episode", number, local_episodes);
	}

	action
}

/// Opens the episode's file. Disabled when it isn't in the library.
fn play_button(ui: &mut egui::Ui, label: &str, number: u32, episodes: &[LocalEpisode]) {
	let episode = episodes
		.iter()
		.find(|episode| episode.parsed.episode == number);

	let button = ui.add_enabled(
		episode.is_some(),
		egui::Button::new(format!("{label} (#{number})")),
	);

	if button.clicked()
		&& let Some(episode) = episode
	{
		if let Err(err) = open::that_detached(&episode.path) {
			log::warn!("could not open {}: {err}", episode.path.display());
		}
		ui.close();
	}
}

fn progress_cell(
	ui: &mut egui::Ui,
	anime_id: AniListId,
	progress: u32,
	total: Option<u32>,
	episodes: &[LocalEpisode],
) -> Option<ProgressChange> {
	let episodes_text = total.map_or_else(|| "?".to_owned(), |total| total.to_string());

	ui.spacing_mut().item_spacing.x = 2.0;

	let bar = progress_bar(ui, progress, total, episodes);

	let size = egui::vec2(24.0, ui.available_height());
	ui.allocate_ui_with_layout(
		size,
		egui::Layout::right_to_left(egui::Align::Center),
		|ui| {
			ui.label(progress.to_string());
		},
	);
	ui.label("/");
	ui.allocate_ui_with_layout(
		size,
		egui::Layout::left_to_right(egui::Align::Center),
		|ui| {
			ui.label(episodes_text);
		},
	);

	let row_rect = egui::Rect::from_x_y_ranges(
		egui::Rangef::EVERYTHING,
		ui.max_rect()
			.y_range()
			.expand(0.5 * ui.spacing().item_spacing.y),
	);
	let row_hovered = ui.ctx().rect_contains_pointer(ui.layer_id(), row_rect);

	if !row_hovered {
		return None;
	}

	let button_size = egui::vec2(bar.height(), bar.height());

	let decrement_rect = egui::Rect::from_min_size(bar.left_top(), button_size);
	let increment_rect =
		egui::Rect::from_min_size(bar.right_top() - egui::vec2(bar.height(), 0.0), button_size);

	let can_decrement = progress > 0;
	let can_increment = total.is_none_or(|total| progress < total);

	let decrement = can_decrement.then(|| bar_button(ui, decrement_rect, "−"));
	let increment = can_increment.then(|| bar_button(ui, increment_rect, "+"));

	if decrement.is_some_and(|button| button.clicked()) {
		return Some(ProgressChange {
			anime_id,
			progress: progress - 1,
		});
	}
	if increment.is_some_and(|button| button.clicked()) {
		return Some(ProgressChange {
			anime_id,
			progress: progress + 1,
		});
	}

	None
}

#[expect(
	clippy::cast_precision_loss,
	reason = "episode counts are far below 2^24"
)]
fn progress_bar(
	ui: &mut egui::Ui,
	progress: u32,
	total: Option<u32>,
	episodes: &[LocalEpisode],
) -> egui::Rect {
	// Progress bar background
	let (rect, _response) = ui.allocate_exact_size(egui::vec2(145.0, 12.0), egui::Sense::hover());

	ui.painter()
		.rect_filled(rect, 0.0, ui.visuals().extreme_bg_color);

	// Downloaded episodes strip background
	let episode_strip =
		egui::Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - 3.0), rect.max);

	ui.painter()
		.rect_filled(episode_strip, 0.0, ui.visuals().widgets.inactive.bg_fill);

	// Progress bar fill
	let fraction = match (progress, total) {
		(0, _) => 0.0,
		(_, Some(total)) => progress as f32 / total as f32,
		_ => 0.5,
	};

	let filled = egui::Rect::from_min_size(
		rect.min,
		egui::vec2(rect.width() * fraction.clamp(0.0, 1.0), rect.height()),
	);

	ui.painter()
		.rect_filled(filled, 0.0, egui::Color32::from_rgb(96, 198, 83));

	// Downloaded episodes strip fill
	if let Some(total) = total {
		let episode_width = episode_strip.width() / total as f32;
		for episode in episodes {
			let episode_number = episode.parsed.episode;
			if !(1..=total).contains(&episode_number) {
				continue;
			}

			let left = episode_strip.left() + (episode_number - 1) as f32 * episode_width;
			let episode_fill_strip = egui::Rect::from_min_max(
				egui::pos2(left, episode_strip.top()),
				egui::pos2(left + episode_width, episode_strip.bottom()),
			);
			ui.painter().rect_filled(
				episode_fill_strip,
				0.0,
				egui::Color32::from_rgb(75, 153, 64),
			);
		}
	}

	rect
}

fn bar_button(ui: &mut egui::Ui, rect: egui::Rect, symbol: &str) -> egui::Response {
	let response = ui.allocate_rect(rect, egui::Sense::click());
	let visuals = ui.style().interact(&response);

	ui.painter().rect_filled(rect, 0.0, visuals.weak_bg_fill);
	ui.painter().text(
		rect.center(),
		egui::Align2::CENTER_CENTER,
		symbol,
		egui::FontId::monospace(11.0),
		visuals.text_color(),
	);

	response
}

fn format_label(format: AnimeFormat) -> &'static str {
	match format {
		AnimeFormat::Tv => "TV",
		AnimeFormat::TvShort => "TV Short",
		AnimeFormat::Movie => "Movie",
		AnimeFormat::Special => "Special",
		AnimeFormat::Ova => "OVA",
		AnimeFormat::Ona => "ONA",
		AnimeFormat::Music => "Music",
		AnimeFormat::Other => "?",
	}
}

fn season_label(season: AnimeSeason) -> &'static str {
	match season {
		AnimeSeason::Winter => "Winter",
		AnimeSeason::Spring => "Spring",
		AnimeSeason::Summer => "Summer",
		AnimeSeason::Fall => "Fall",
	}
}

fn updated_label(updated_at: i64) -> String {
	const MINUTE: i64 = 60;
	const HOUR: i64 = 60 * MINUTE;
	const DAY: i64 = 24 * HOUR;

	let Ok(timestamp) = jiff::Timestamp::from_second(updated_at) else {
		return "-".to_owned();
	};
	let seconds = jiff::Timestamp::now().duration_since(timestamp).as_secs();

	match seconds {
		s if s < MINUTE => "just now".to_owned(),
		s if s < HOUR => ago(s / MINUTE, "minute"),
		s if s < DAY => ago(s / HOUR, "hour"),
		s if s < 21 * DAY => ago(s / DAY, "day"),
		_ => {
			let date = timestamp.to_zoned(jiff::tz::TimeZone::system()).date();
			if date.year() == jiff::Zoned::now().year() {
				date.strftime("%B %-d").to_string()
			} else {
				date.to_string()
			}
		}
	}
}

fn ago(n: i64, unit: &str) -> String {
	let plural = if n == 1 { "" } else { "s" };
	format!("{n} {unit}{plural} ago")
}
