use eframe::egui;

use crate::error::Error;

use super::style;

#[derive(Debug)]
pub enum Status {
	Scanning,
	Scanned { episodes: usize },
	Syncing,
	Synced,
	ProgressUpdated { title: String, progress: u32 },
	Error(Error),
}

pub fn show(ui: &mut egui::Ui, status: Option<&Status>) {
	egui::Panel::bottom("statusbar")
		.frame(style::bar_frame(ui))
		.resizable(false)
		.exact_size(24.0)
		.show(ui, |ui| {
			ui.horizontal_centered(|ui| match status {
				Some(Status::Error(error)) => {
					let text =
						egui::RichText::new(error.to_string()).color(ui.visuals().error_fg_color);
					ui.add(egui::Label::new(text).truncate());
				}
				Some(Status::Scanning) => {
					ui.weak("Scanning library…");
				}
				Some(Status::Scanned { episodes }) => {
					ui.weak(format!("{episodes} episodes found"));
				}
				Some(Status::Syncing) => {
					ui.weak("Syncing lists…");
				}
				Some(Status::Synced) => {
					ui.weak("Lists synced");
				}
				Some(Status::ProgressUpdated { title, progress }) => {
					ui.weak(format!("{title}: progress set to {progress}"));
				}
				None => {}
			});
		});
}
