use azusa_core::{
	anime::{AniListId, ListEntry},
	library::TitleAliases,
};
use eframe::egui;

use crate::ui::{cover, selectable_list};

const NOT_FOUND: &str = "Couldn't find this anime in your lists";
const COVER_WIDTH: f32 = 200.0;

/// State of an open anime info view.
#[derive(PartialEq)]
pub struct Page {
	pub anime_id: AniListId,
	selected: Option<usize>,
	new_alias: String,
}

impl Page {
	pub fn new(anime_id: AniListId) -> Self {
		Self {
			anime_id,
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
	entry: Option<&ListEntry>,
	aliases: &TitleAliases,
) -> Option<Action> {
	if ui.button("← Back").clicked() {
		return Some(Action::Back);
	}

	let Some(entry) = entry else {
		ui.label(NOT_FOUND);
		return None;
	};

	ui.horizontal_top(|ui| {
		cover::show(ui, &entry.anime, COVER_WIDTH);

		ui.vertical(|ui| details(ui, page, entry, aliases)).inner
	})
	.inner
}

fn details(
	ui: &mut egui::Ui,
	page: &mut Page,
	entry: &ListEntry,
	aliases: &TitleAliases,
) -> Option<Action> {
	let title = &entry.anime.title.romaji;
	ui.heading(title);

	// Links
	ui.horizontal(|ui| {
		let anilist_url = format!("https://anilist.co/anime/{}", entry.anime.anilist_id.0);
		ui.hyperlink_to("View on AniList ↗", anilist_url);

		if let Some(mal_id) = entry.anime.mal_id {
			let mal_url = format!("https://myanimelist.net/anime/{}", mal_id.0);
			ui.hyperlink_to("View on MyAnimeList ↗", mal_url);
		}
	});

	ui.add_space(8.0);

	let alias_titles = alias_titles(aliases, entry.anime.anilist_id);

	ui.strong("Alternative titles");
	selectable_list::show(ui, alias_titles.iter().copied(), &mut page.selected);

	ui.horizontal(|ui| alias_controls(ui, page, &alias_titles))
		.inner
}

/// Sorted titles aliased to an anime.
fn alias_titles(aliases: &TitleAliases, anime_id: AniListId) -> Vec<&str> {
	let mut titles: Vec<&str> = aliases
		.iter()
		.filter(|&(_, &id)| id == anime_id)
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
