use eframe::egui;

/// A framed and scrollable list where one item can be selected by its index.
pub fn show(
	ui: &mut egui::Ui,
	items: impl IntoIterator<Item = impl Into<egui::WidgetText>>,
	selected: &mut Option<usize>,
) {
	egui::Frame::group(ui.style())
		.inner_margin(0)
		.show(ui, |ui| {
			egui::ScrollArea::vertical()
				.max_height(120.0)
				.auto_shrink(false)
				.show(ui, |ui| {
					ui.spacing_mut().item_spacing.y = 0.0;
					ui.with_layout(egui::Layout::top_down_justified(egui::Align::LEFT), |ui| {
						for (i, item) in items.into_iter().enumerate() {
							ui.selectable_value(selected, Some(i), item);
						}
					});
				});
		});
}
