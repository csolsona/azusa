use azusa_core::{
	anime::{EntryStatus, ListEntry},
	library::LocalEpisode,
};
use eframe::egui;

use crate::{
	playback::{self, NowPlaying},
	sync::ProgressChange,
	ui::{cover, style},
};

const PROGRESS_BUTTON_SIZE: egui::Vec2 = egui::vec2(25.0, 25.0);
const COVER_WIDTH: f32 = 140.0;

pub fn show(
	ui: &mut egui::Ui,
	playing: Option<&NowPlaying>,
	entry: Option<&ListEntry>,
	episodes: &[LocalEpisode],
	auto_update: bool,
) -> Option<ProgressChange> {
	let (Some(playing), Some(entry)) = (playing, entry) else {
		ui.label("Nothing playing");
		return None;
	};

	ui.horizontal_top(|ui| {
		cover::show(ui, &entry.anime, COVER_WIDTH);

		ui.vertical(|ui| details(ui, playing, entry, episodes, auto_update))
			.inner
	})
	.inner
}

fn details(
	ui: &mut egui::Ui,
	playing: &NowPlaying,
	entry: &ListEntry,
	episodes: &[LocalEpisode],
	auto_update: bool,
) -> Option<ProgressChange> {
	let title = &entry.anime.title.romaji;

	ui.heading(title);

	let state = if playing.open {
		"Now playing"
	} else {
		"Last played"
	};
	ui.label(format!("{state}: Episode {}", playing.file.episode));

	let progress = entry.progress;
	let total = entry.anime.episodes;

	let out_of_order = !playing.is_next_episode(progress) && !playing.is_last_watched(progress);

	if playing.open && out_of_order {
		ui.label(egui::RichText::new("Not the next episode!").color(ui.visuals().warn_fg_color));
		if auto_update {
			ui.label(
				egui::RichText::new("Progress won't update automatically")
					.color(ui.visuals().warn_fg_color),
			);
		}
	}

	let anime_id = entry.anime.anilist_id;
	let mut change = None;

	let plus_border = if playing.open && out_of_order {
		Some(ui.visuals().warn_fg_color)
	} else if playing.is_last_watched(progress) {
		Some(style::status_color(EntryStatus::Watching))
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
				anime_id,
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
				anime_id,
				progress: progress + 1,
			});
		}
	});

	let next = playing.file.episode + 1;
	if total.is_none_or(|total| next <= total) {
		// Watching the episode the list expects: wait until its progress is saved
		let waiting = playing.is_next_episode(progress);

		let episode = episodes
			.iter()
			.find(|episode| episode.parsed.episode == next);

		let button = ui
			.add_enabled(
				!waiting && episode.is_some(),
				egui::Button::new(format!("Play next episode (#{next})")),
			)
			.on_disabled_hover_text(if waiting {
				"Update the progress first"
			} else {
				"Not in your library"
			});

		if button.clicked()
			&& let Some(episode) = episode
		{
			playback::open_episode(episode);
		}
	}

	change
}
