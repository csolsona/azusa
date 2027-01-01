use azusa_core::{anime::ListEntry, library::LocalEpisode};
use eframe::egui;

use crate::{sync::ProgressChange, ui::style};

/// Shows the progress bar with its buttons and the episode count.
pub fn show(
	ui: &mut egui::Ui,
	entry: &ListEntry,
	episodes: &[LocalEpisode],
	table_x_range: egui::Rangef,
) -> Option<ProgressChange> {
	let anime_id = entry.anime.anilist_id;
	let progress = entry.progress;
	let total = entry.anime.episodes;
	let episodes_text = total.map_or_else(|| "?".to_owned(), |total| total.to_string());

	ui.spacing_mut().item_spacing.x = 2.0;

	let bar = progress_bar(
		ui,
		progress,
		entry.anime.aired_episodes,
		total,
		episodes,
		style::status_color(entry.status),
	);

	let size = egui::vec2(24.0, ui.available_height());
	ui.allocate_ui_with_layout(
		size,
		egui::Layout::right_to_left(egui::Align::Center),
		|ui| {
			if progress == 0 {
				ui.weak("0");
			} else {
				ui.label(progress.to_string());
			}
		},
	);
	ui.weak("/");
	ui.allocate_ui_with_layout(
		size,
		egui::Layout::left_to_right(egui::Align::Center),
		|ui| {
			if total.is_some() {
				ui.label(episodes_text);
			} else {
				ui.weak(episodes_text);
			}
		},
	);

	let row_rect = egui::Rect::from_x_y_ranges(
		table_x_range,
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
	aired: Option<u32>,
	total: Option<u32>,
	episodes: &[LocalEpisode],
	color: egui::Color32,
) -> egui::Rect {
	// Progress bar background
	let (rect, _response) = ui.allocate_exact_size(egui::vec2(145.0, 12.0), egui::Sense::hover());

	ui.painter()
		.rect_filled(rect, 0.0, ui.visuals().extreme_bg_color);

	let episode_strip =
		egui::Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - 3.0), rect.max);

	// Aired episodes strip
	let aired_fraction = match (aired, total) {
		(Some(0), _) => 0.0,
		(Some(aired), Some(total)) => aired as f32 / total as f32,
		_ => 1.0,
	};

	let aired_strip = egui::Rect::from_min_size(
		episode_strip.min,
		egui::vec2(
			episode_strip.width() * aired_fraction.clamp(0.0, 1.0),
			episode_strip.height(),
		),
	);

	ui.painter()
		.rect_filled(aired_strip, 0.0, ui.visuals().widgets.inactive.bg_fill);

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

	ui.painter().rect_filled(filled, 0.0, color);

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
				egui::Color32::from_rgb(0x1F, 0x7A, 0x28),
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
