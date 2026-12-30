use std::collections::HashMap;

use azusa_core::{
	anime::{AniListId, AnimeFormat, AnimeSeason, ListEntry},
	library::LocalEpisode,
};
use eframe::egui;
use egui_extras::{Column, TableBuilder, TableRow};

use crate::{
	config::AnimeListConfig,
	playback,
	sync::ProgressChange,
	ui::anime_list::{SortOrder, progress, sort::SortColumn},
};

const EDGE_MARGIN: f32 = 8.0;

pub enum Action {
	SetProgress(ProgressChange),
	OpenAnimeInfo(AniListId),
}

pub fn show(
	ui: &mut egui::Ui,
	id_salt: impl egui::AsIdSalt,
	entries: &[&ListEntry],
	sort_order: &mut SortOrder,
	matched: Option<&HashMap<AniListId, Vec<LocalEpisode>>>,
	config: &AnimeListConfig,
) -> Option<Action> {
	let mut action = None;

	egui::ScrollArea::horizontal().show(ui, |ui| {
		// Taken here because inside a cell the clip rect only covers its own column
		let table_x_range = ui.clip_rect().x_range();

		TableBuilder::new(ui)
			.id_salt(id_salt)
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
			.header(23.0, |header| header_row(header, sort_order))
			.body(|body| {
				body.rows(20.0, entries.len(), |row| {
					let entry = entries[row.index()];
					if let Some(row_action) = entry_row(row, entry, matched, table_x_range, config)
					{
						action = Some(row_action);
					}
				});
			});
	});

	action
}

fn header_row(mut header: TableRow<'_, '_>, sort_order: &mut SortOrder) {
	// Anime title
	sortable_header(
		&mut header,
		sort_order,
		SortColumn::AnimeTitle,
		"Anime title",
		egui::Align::Min,
	);

	// Progress
	sortable_header(
		&mut header,
		sort_order,
		SortColumn::Progress,
		"Progress",
		egui::Align::Center,
	);

	// Score
	sortable_header(
		&mut header,
		sort_order,
		SortColumn::Score,
		"Score",
		egui::Align::Center,
	);

	// Type
	sortable_header(
		&mut header,
		sort_order,
		SortColumn::Type,
		"Type",
		egui::Align::Center,
	);

	// Season
	sortable_header(
		&mut header,
		sort_order,
		SortColumn::Season,
		"Season",
		egui::Align::Max,
	);

	// Last updated
	sortable_header(
		&mut header,
		sort_order,
		SortColumn::LastUpdated,
		"Last updated",
		egui::Align::Center,
	);
}

fn sortable_header(
	header: &mut TableRow<'_, '_>,
	sort_order: &mut SortOrder,
	column: SortColumn,
	label: &str,
	align: egui::Align,
) {
	let is_first_column = header.col_index() == 0;

	let arrow = match (sort_order.column == column, sort_order.descending) {
		(false, _) => "",
		(true, false) => "⏶",
		(true, true) => "⏷",
	};

	let (_, response) = header.col(|ui| {
		let cell = ui.response();
		if cell.hovered() {
			let fill = ui.visuals().selection.bg_fill.gamma_multiply(0.3);
			ui.painter().rect_filled(cell.rect, 0.0, fill);
		}

		match align {
			egui::Align::Min => {
				if is_first_column {
					ui.add_space(EDGE_MARGIN);
				}
				ui.strong(format!("{label} {arrow}"));
			}
			egui::Align::Center => {
				ui.centered_and_justified(|ui| {
					ui.strong(format!("{label} {arrow}"));
				});
			}
			egui::Align::Max => {
				ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
					// Separate labels keep the text still
					ui.spacing_mut().item_spacing.x = 3.0;
					ui.strong(label);
					ui.strong(arrow);
				});
			}
		}
	});

	if response.clicked() {
		sort_order.select(column);
	}
}

fn entry_row(
	mut row: TableRow<'_, '_>,
	entry: &ListEntry,
	matched: Option<&HashMap<AniListId, Vec<LocalEpisode>>>,
	table_x_range: egui::Rangef,
	config: &AnimeListConfig,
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

	let next_episode_downloaded = local_episodes
		.iter()
		.any(|episode| episode.parsed.episode == entry.progress + 1);

	let cover_width = config.cover_preview.width();

	// Title
	let (_, title_cell) = row.col(|ui| {
		ui.add_space(EDGE_MARGIN);
		let mut text = egui::RichText::new(title);
		if next_episode_downloaded {
			text = text.strong();
		}
		// With covers on, the cell's tooltip already shows the full title.
		ui.add(egui::Label::new(text).show_tooltip_when_elided(cover_width.is_none()));
	});

	if let Some(cover_width) = cover_width {
		title_cell.on_hover_ui_at_pointer(|ui| {
			ui.set_max_width(cover_width);
			ui.label(title);
			if let Some(cover_url) = &entry.anime.cover_url {
				// Fixed width, because the tooltip keeps the height it had while the cover was loading.
				let size = egui::vec2(cover_width, f32::INFINITY);
				ui.add(egui::Image::new(cover_url).fit_to_exact_size(size));
			}
		});
	}

	// Progress
	row.col(|ui| {
		action = progress::show(ui, entry, local_episodes, table_x_range).map(Action::SetProgress);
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
		playback::open_episode(episode);
		ui.close();
	}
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
			let date = timestamp
				.to_zoned_datetime(jiff::tz::TimeZone::system())
				.date();
			if date.year() == jiff::ZonedDateTime::now().year() {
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
