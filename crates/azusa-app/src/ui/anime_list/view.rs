use std::collections::HashMap;

use azusa_core::{
	anime::{AniListId, EntryStatus, ListEntry},
	library::LocalEpisode,
};
use eframe::egui;

use crate::ui::anime_list::{Action, SortOrder, status_tabs, table};

pub fn show(
	ui: &mut egui::Ui,
	entries: &[ListEntry],
	selected_status: &mut EntryStatus,
	sort_order: &mut SortOrder,
	matched: Option<&HashMap<AniListId, Vec<LocalEpisode>>>,
) -> Option<Action> {
	status_tabs::show(ui, selected_status);

	let mut tab_entries: Vec<&ListEntry> = entries
		.iter()
		.filter(|entry| entry.status == *selected_status)
		.collect();

	sort_order.sort(&mut tab_entries);

	ui.style_mut().interaction.selectable_labels = false;
	table::show(ui, &tab_entries, sort_order, matched)
}
