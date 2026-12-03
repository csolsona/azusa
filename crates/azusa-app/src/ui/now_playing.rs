use azusa_core::anilist::MediaList;
use eframe::egui;

use crate::{playback::NowPlaying, sync::ProgressChange};

const PROGRESS_BUTTON_SIZE: egui::Vec2 = egui::vec2(25.0, 25.0);

pub fn show(
	ui: &mut egui::Ui,
	playing: Option<&NowPlaying>,
	entry: Option<&MediaList>,
	auto_update: bool,
) -> Option<ProgressChange> {
	if let Some(playing) = playing
		&& let Some(entry) = entry
	{
		let title = entry
			.media
			.as_ref()
			.and_then(|media| media.title.as_ref())
			.and_then(|title| title.romaji.as_deref())
			.unwrap_or("Unknown title");

		ui.heading(title);

		let state = if playing.open {
			"Now playing"
		} else {
			"Last played"
		};
		ui.label(format!("{state}: Episode {}", playing.file.episode));

		let out_of_order =
			!playing.is_next_episode(entry.progress) && !playing.is_last_watched(entry.progress);

		if playing.open && out_of_order {
			ui.label(
				egui::RichText::new("Not the next episode!").color(ui.visuals().warn_fg_color),
			);
			if auto_update {
				ui.label(
					egui::RichText::new("Progress won't update automatically")
						.color(ui.visuals().warn_fg_color),
				);
			}
		}

		let progress = u32::try_from(entry.progress.unwrap_or(0)).unwrap_or(0);
		let total = entry
			.media
			.as_ref()
			.and_then(|media| media.episodes)
			.and_then(|total| u32::try_from(total).ok())
			.filter(|&total| total > 0);
		let entry_id = entry.id;
		let mut change = None;

		let plus_border = if playing.open && out_of_order {
			Some(ui.visuals().warn_fg_color)
		} else if playing.is_last_watched(entry.progress) {
			Some(egui::Color32::from_rgb(96, 198, 83))
		} else {
			None
		};

		ui.horizontal(|ui| {
			// Size comes from min_size
			ui.spacing_mut().button_padding.x = 0.0;

			let minus = ui.add_enabled(
				progress > 0,
				egui::Button::new(egui::RichText::new("−").monospace().size(16.0))
					.min_size(PROGRESS_BUTTON_SIZE),
			);
			if minus.clicked() {
				change = Some(ProgressChange {
					entry_id,
					progress: progress - 1,
				});
			}

			ui.label(format!(
				"{progress} / {}",
				total.map_or("?".to_owned(), |total| total.to_string())
			));

			let can_increment = total.is_none_or(|total| progress < total);
			let plus = ui.add_enabled(
				can_increment,
				egui::Button::new(egui::RichText::new("+").monospace().size(16.0))
					.min_size(PROGRESS_BUTTON_SIZE),
			);
			if let Some(border_color) = plus_border {
				ui.painter().rect_stroke(
					plus.rect,
					0.0,
					egui::Stroke::new(2.0, border_color),
					egui::StrokeKind::Inside,
				);
			}
			if plus.clicked() {
				change = Some(ProgressChange {
					entry_id,
					progress: progress + 1,
				});
			}
		});

		change
	} else {
		ui.label("Nothing playing");
		None
	}
}
