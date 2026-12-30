use azusa_core::anime::EntryStatus;
use eframe::egui;

use crate::ui::style;

pub fn show(ui: &mut egui::Ui, selected: &mut EntryStatus, search: &mut String) {
	let row = ui.horizontal(|ui| {
		ui.spacing_mut().item_spacing.x = 0.0;
		let mut selected_rect = None;

		let searching = !search.trim().is_empty();

		for status in EntryStatus::ALL {
			let is_selected = !searching && *selected == status;
			let response = status_tab(ui, status, is_selected);

			if is_selected {
				selected_rect = Some(response.rect);
			}
			if response.clicked() {
				*selected = status;
				search.clear();
			}
		}

		ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
			ui.add(
				egui::TextEdit::singleline(search)
					.hint_text("Search")
					.desired_width(180.0),
			);
		});

		selected_rect
	});

	let border = ui.visuals().widgets.noninteractive.bg_stroke;
	let area = ui.clip_rect();
	let painter = ui.painter();

	if let Some(tab) = row.inner {
		// The gap under the selected tab makes it look connected to the table.
		if tab.left() > area.left() {
			painter.hline(area.left()..=tab.left(), tab.bottom(), border);
		}
		painter.hline(tab.right()..=area.right(), tab.bottom(), border);
	} else {
		painter.hline(area.x_range(), row.response.rect.bottom(), border);
	}
}

fn status_tab(ui: &mut egui::Ui, status: EntryStatus, selected: bool) -> egui::Response {
	let response = ui
		.scope(|ui| {
			let visuals = ui.visuals_mut();
			let (rest, hover) = if selected {
				(visuals.panel_fill, visuals.panel_fill)
			} else {
				(
					visuals.faint_bg_color,
					visuals.selection.bg_fill.gamma_multiply(0.4),
				)
			};

			let widgets = &mut visuals.widgets;
			widgets.inactive.weak_bg_fill = rest;
			for state in [&mut widgets.hovered, &mut widgets.active] {
				state.weak_bg_fill = hover;
				state.bg_stroke = egui::Stroke::NONE;
			}

			ui.add(egui::Button::new(status_label(status)).min_size(egui::vec2(0.0, 22.0)))
		})
		.inner;

	if selected {
		let rect = response.rect;
		let border = ui.visuals().widgets.noninteractive.bg_stroke;
		let emphasis = egui::Stroke::new(2.0, style::status_color(status));
		let painter = ui.painter();

		// At the panel edge, the sidebar's border already acts as the tab's left border.
		if rect.left() > ui.clip_rect().left() {
			painter.vline(rect.left(), rect.y_range(), border);
		}
		painter.vline(rect.right(), rect.y_range(), border);
		painter.hline(rect.x_range(), rect.top(), emphasis);
	}

	response
}

fn status_label(status: EntryStatus) -> &'static str {
	match status {
		EntryStatus::Watching => "Watching",
		EntryStatus::Completed => "Completed",
		EntryStatus::Paused => "Paused",
		EntryStatus::Dropped => "Dropped",
		EntryStatus::Planning => "Planning",
		EntryStatus::Rewatching => "Rewatching",
	}
}
