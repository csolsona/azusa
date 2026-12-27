use azusa_core::anime::EntryStatus;
use eframe::egui;

pub fn apply_default_styles(ctx: &egui::Context) {
	ctx.all_styles_mut(|style| {
		let widgets = &mut style.visuals.widgets;
		for state in [
			&mut widgets.noninteractive,
			&mut widgets.inactive,
			&mut widgets.hovered,
			&mut widgets.active,
			&mut widgets.open,
		] {
			state.corner_radius = egui::CornerRadius::ZERO;
		}
	});
}

pub fn bar_frame(ui: &egui::Ui) -> egui::Frame {
	let visuals = ui.visuals();
	let fill = if visuals.dark_mode {
		egui::Color32::from_gray(36)
	} else {
		visuals.panel_fill
	};
	egui::Frame::side_top_panel(ui.style()).fill(fill)
}

/// The colour of each list status (mostly taken from `MyAnimeList`).
pub fn status_color(status: EntryStatus) -> egui::Color32 {
	match status {
		EntryStatus::Watching => egui::Color32::from_rgb(0x2D, 0xB0, 0x39),
		EntryStatus::Completed => egui::Color32::from_rgb(0x26, 0x44, 0x8F),
		EntryStatus::Paused => egui::Color32::from_rgb(0xE7, 0xB7, 0x15),
		EntryStatus::Dropped => egui::Color32::from_rgb(0xA1, 0x2F, 0x31),
		EntryStatus::Planning => egui::Color32::from_rgb(0x8F, 0x8F, 0x8F),
		EntryStatus::Rewatching => egui::Color32::from_rgb(0x1D, 0xA0, 0x9A),
	}
}
