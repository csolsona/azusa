use std::collections::HashMap;

use azusa_core::{
	anime::{AniListId, EntryStatus, ListEntry},
	library::LocalEpisode,
};
use eframe::egui;

use crate::{
	config::AnimeListConfig,
	ui::anime_list::{Action, SortOrder, status_tabs, table},
};

pub fn show(
	ui: &mut egui::Ui,
	entries: &[ListEntry],
	selected_status: &mut EntryStatus,
	sort_order: &mut SortOrder,
	search: &mut String,
	matched: Option<&HashMap<AniListId, Vec<LocalEpisode>>>,
	config: &AnimeListConfig,
) -> Option<Action> {
	status_tabs::show(ui, selected_status, search);

	let query = search.trim().to_lowercase();

	let mut visible_entries: Vec<&ListEntry> = entries
		.iter()
		.filter(|entry| {
			if query.is_empty() {
				entry.status == *selected_status
			} else {
				matches_search(entry, &query)
			}
		})
		.collect();

	sort_order.sort(&mut visible_entries);

	ui.style_mut().interaction.selectable_labels = false;
	table::show(
		ui,
		(*selected_status, &query),
		&visible_entries,
		sort_order,
		matched,
		config,
	)
}

fn matches_search(entry: &ListEntry, query: &str) -> bool {
	let title = &entry.anime.title;

	[
		Some(title.romaji.as_str()),
		title.english.as_deref(),
		Some(title.native.as_str()),
	]
	.into_iter()
	.flatten()
	.any(|title| title.to_lowercase().contains(query))
}
