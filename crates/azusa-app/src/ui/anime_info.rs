use azusa_core::anilist::MediaList;
use eframe::egui;

pub fn show(ui: &mut egui::Ui, entry: Option<&MediaList>) -> bool {
	let back = ui.button("← Back").clicked();

	let Some(entry) = entry else {
		ui.label("Couldn't find this anime in your lists");
		return back;
	};

	let title = entry
		.media
		.as_ref()
		.and_then(|media| media.title.as_ref())
		.and_then(|title| title.romaji.as_deref())
		.unwrap_or("Unknown title");

	ui.heading(title);

	back
}
