use azusa_core::{anilist::MediaList, library::TitleAliases};
use eframe::egui;

use super::selectable_list;

const NOT_FOUND: &str = "Couldn't find this anime in your lists";

/// State of an open anime info view.
#[derive(PartialEq)]
pub struct Page {
	pub media_id: i32,
	selected: Option<usize>,
	new_alias: String,
}

impl Page {
	pub fn new(media_id: i32) -> Self {
		Self {
			media_id,
			selected: None,
			new_alias: String::new(),
		}
	}
}

pub enum Action {
	Back,
	AddAlias(String),
	RemoveAlias(String),
}

pub fn show(
	ui: &mut egui::Ui,
	page: &mut Page,
	entry: Option<&MediaList>,
	aliases: &TitleAliases,
) -> Option<Action> {
	if ui.button("← Back").clicked() {
		return Some(Action::Back);
	}

	let Some(entry) = entry else {
		ui.label(NOT_FOUND);
		return None;
	};
	let Some(media) = entry.media.as_ref() else {
		ui.label(NOT_FOUND);
		return None;
	};

	let title = media
		.title
		.as_ref()
		.and_then(|title| title.romaji.as_deref())
		.unwrap_or("Unknown title");
	ui.heading(title);

	let alias_titles = alias_titles(aliases, media.id);

	ui.strong("Alternative titles");
	selectable_list::show(ui, alias_titles.iter().copied(), &mut page.selected);

	ui.horizontal(|ui| alias_controls(ui, page, &alias_titles))
		.inner
}

/// Sorted titles aliased to an anime.
fn alias_titles(aliases: &TitleAliases, media_id: i32) -> Vec<&str> {
	let mut titles: Vec<&str> = aliases
		.iter()
		.filter(|&(_, &id)| id == media_id)
		.map(|(title, _)| title.as_str())
		.collect();
	titles.sort_unstable();
	titles
}

/// Text field and buttons to add or remove an alias.
fn alias_controls(ui: &mut egui::Ui, page: &mut Page, alias_titles: &[&str]) -> Option<Action> {
	let input = ui.text_edit_singleline(&mut page.new_alias);
	let new_alias = page.new_alias.trim().to_owned();

	let add_clicked = ui
		.add_enabled(!new_alias.is_empty(), egui::Button::new("Add"))
		.clicked();
	let enter_pressed = input.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
	let remove_clicked = ui
		.add_enabled(page.selected.is_some(), egui::Button::new("Remove"))
		.clicked();

	if (add_clicked || enter_pressed) && !new_alias.is_empty() {
		page.new_alias.clear();
		return Some(Action::AddAlias(new_alias));
	}

	if remove_clicked && let Some(alias) = page.selected.and_then(|i| alias_titles.get(i)) {
		page.selected = None;
		return Some(Action::RemoveAlias((*alias).to_owned()));
	}

	None
}
