use std::collections::HashMap;

use azusa_core::{
	anime::{AniListId, EntryStatus, ListEntry},
	library::LocalEpisode,
};
use eframe::egui;

use crate::ui::anime_list::{Action, status_tabs, table};

pub fn show(
	ui: &mut egui::Ui,
	entries: &[ListEntry],
	selected_status: &mut EntryStatus,
	matched: Option<&HashMap<AniListId, Vec<LocalEpisode>>>,
) -> Option<Action> {
	status_tabs::show(ui, selected_status);

	let tab_entries: Vec<&ListEntry> = entries
		.iter()
		.filter(|entry| entry.status == *selected_status)
		.collect();

	ui.style_mut().interaction.selectable_labels = false;
	table::show(ui, &tab_entries, matched)
}
