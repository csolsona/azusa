use azusa_core::anime::Anime;
use eframe::egui;

/// Shows the cover of an anime, if it has one.
pub fn show(ui: &mut egui::Ui, anime: &Anime, width: f32) {
	if let Some(cover_url) = &anime.cover_url {
		// Fixed width, because tooltips keep the height they had while the cover was loading.
		let size = egui::vec2(width, f32::INFINITY);
		ui.add(egui::Image::new(cover_url).fit_to_exact_size(size));
	}
}
