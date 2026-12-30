use eframe::egui;

use crate::{
	account::MalConnection,
	config::{
		AnimeListConfig, AutoUpdateConfig, Config, CoverPreview, LibraryConfig, PlaybackConfig,
		ProgressUpdate,
	},
	ui::{selectable_list, style},
};

/// What the user asked for in the settings window.
pub enum Action {
	FoldersChanged,
	LogOutAniList,
	ConnectMal,
	DisconnectMal,
}

#[derive(Default)]
pub struct Settings {
	pub open: bool,
	view: SettingsView,

	draft: Option<Config>,

	library_page: LibraryPage,
	playback_page: PlaybackPage,
}

#[derive(Default, PartialEq)]
enum SettingsView {
	#[default]
	Accounts,
	Library,
	AnimeList,
	Playback,
	About,
}

impl Settings {
	/// Opens the window on the accounts tab.
	pub fn open_accounts(&mut self) {
		self.view = SettingsView::Accounts;
		self.open = true;
	}

	#[must_use]
	pub fn show(
		&mut self,
		ui: &mut egui::Ui,
		config: &mut Config,
		anilist_name: Option<&str>,
		mal: Option<&MalConnection>,
	) -> Option<Action> {
		if !self.open {
			return None;
		}

		ui.ctx().show_viewport_immediate(
			egui::ViewportId::from_hash_of("settings"),
			egui::ViewportBuilder::default()
				.with_title("Settings")
				.with_inner_size([630.0, 700.0]),
			|ui, _class| {
				let mut close = ui.input(|i| i.viewport().close_requested());
				let mut action = None;

				let draft = self.draft.get_or_insert_with(|| config.clone());

				egui::Panel::left("settings_navbar")
					.frame(style::bar_frame(ui))
					.resizable(false)
					.exact_size(120.0)
					.show(ui, |ui| {
						ui.selectable_value(&mut self.view, SettingsView::Accounts, "Accounts");
						ui.selectable_value(&mut self.view, SettingsView::Library, "Library");
						ui.selectable_value(&mut self.view, SettingsView::AnimeList, "Anime list");
						ui.selectable_value(&mut self.view, SettingsView::Playback, "Playback");
						ui.selectable_value(&mut self.view, SettingsView::About, "About");
					});

				egui::Panel::bottom("settings_actions")
					.frame(egui::Frame::central_panel(ui.style()).inner_margin(8))
					.show_separator_line(false)
					.show(ui, |ui| {
						ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
							if ui.button("Cancel").clicked() {
								close = true;
							}

							if ui.button("Save").clicked() {
								if draft.library != config.library {
									action = Some(Action::FoldersChanged);
								}
								*config = draft.clone();

								close = true;
							}
						})
					});

				let frame = egui::Frame::central_panel(ui.style()).inner_margin(8);

				egui::CentralPanel::default()
					.frame(frame)
					.show(ui, |ui| match self.view {
						SettingsView::Accounts => {
							if let Some(clicked) = accounts_page(ui, anilist_name, mal) {
								action = Some(clicked);
							}
						}
						SettingsView::Library => {
							self.library_page.show(ui, &mut draft.library);
						}
						SettingsView::AnimeList => {
							anime_list_page(ui, &mut draft.anime_list);
						}
						SettingsView::Playback => {
							self.playback_page.show(ui, &mut draft.playback);
						}
						SettingsView::About => about_page(ui),
					});

				if close {
					self.draft = None;
					self.library_page = LibraryPage::default();
					self.playback_page = PlaybackPage::default();
					self.open = false;
				}

				action
			},
		)
	}
}

fn accounts_page(
	ui: &mut egui::Ui,
	anilist_name: Option<&str>,
	mal: Option<&MalConnection>,
) -> Option<Action> {
	ui.heading("Accounts");

	let mut action = None;

	egui::Grid::new("accounts")
		.num_columns(3)
		.spacing([24.0, 8.0])
		.show(ui, |ui| {
			ui.label("AniList");
			match anilist_name {
				Some(name) => {
					ui.label(name);
					if ui.button("Log out").clicked() {
						action = Some(Action::LogOutAniList);
					}
				}
				None => {
					ui.label("Not connected");
				}
			}
			ui.end_row();

			ui.label("MyAnimeList");

			match mal {
				Some(MalConnection::Connected(account)) => {
					ui.label(account.name.as_str());
					if ui.button("Disconnect").clicked() {
						action = Some(Action::DisconnectMal);
					}
				}
				Some(MalConnection::Connecting(_)) => {
					ui.spinner();
					ui.label("Waiting for the browser…");
				}
				Some(MalConnection::Disconnected) => {
					ui.label("Not connected");
					if ui.button("Connect").clicked() {
						action = Some(Action::ConnectMal);
					}
				}
				None => {
					// MyAnimeList mirrors AniList, so it needs an AniList session first
					ui.label("Log in to AniList first");
				}
			}

			ui.end_row();
		});

	if let Some(MalConnection::Connected(account)) = mal
		&& let Some(error) = account.error.as_deref()
	{
		ui.colored_label(ui.visuals().warn_fg_color, format!("⚠ {error}"));
	}

	action
}

#[derive(Default)]
struct LibraryPage {
	selected: Option<usize>,
}

impl LibraryPage {
	fn show(&mut self, ui: &mut egui::Ui, library: &mut LibraryConfig) {
		ui.heading("Library");

		selectable_list::show(
			ui,
			library
				.folders
				.iter()
				.map(|path| path.display().to_string()),
			&mut self.selected,
		);

		ui.horizontal(|ui| {
			if ui.button("Add").clicked()
				&& let Some(path) = rfd::FileDialog::new().pick_folder()
				&& !library.folders.contains(&path)
			{
				library.folders.push(path);
			}

			if ui
				.add_enabled(self.selected.is_some(), egui::Button::new("Remove"))
				.clicked() && let Some(i) = self.selected
			{
				library.folders.remove(i);
				self.selected = None;
			}
		});
	}
}

fn anime_list_page(ui: &mut egui::Ui, anime_list: &mut AnimeListConfig) {
	ui.heading("Anime list");

	ui.strong("Show anime cover when hovering a title");
	egui::Frame::group(ui.style()).show(ui, |ui| {
		ui.horizontal(|ui| {
			let selected = &mut anime_list.cover_preview;
			ui.selectable_value(selected, CoverPreview::Off, "Off");
			ui.selectable_value(selected, CoverPreview::Small, "Small");
			ui.selectable_value(selected, CoverPreview::Medium, "Medium");
			ui.selectable_value(selected, CoverPreview::Large, "Large");
			ui.selectable_value(selected, CoverPreview::ExtraLarge, "Extra large");
		});
	});
}

#[derive(Default)]
struct PlaybackPage {
	last_auto_update: AutoUpdateConfig,
}

impl PlaybackPage {
	fn show(&mut self, ui: &mut egui::Ui, playback: &mut PlaybackConfig) {
		ui.heading("Playback");

		ui.strong("List updates");
		egui::Frame::group(ui.style()).show(ui, |ui| {
			let mut auto_update = matches!(playback.progress_update, ProgressUpdate::Auto(_));
			if ui
				.checkbox(&mut auto_update, "Update progress automatically")
				.changed()
			{
				if auto_update {
					playback.progress_update = ProgressUpdate::Auto(self.last_auto_update.clone());
				} else {
					if let ProgressUpdate::Auto(config) = &playback.progress_update {
						self.last_auto_update = config.clone();
					}
					playback.progress_update = ProgressUpdate::Manual;
				}
			}

			let required_percent = match &mut playback.progress_update {
				ProgressUpdate::Auto(config) => &mut config.required_percent,
				ProgressUpdate::Manual => &mut self.last_auto_update.required_percent,
			};

			let text_color = ui.visuals().widgets.inactive.text_color();
			ui.add_enabled_ui(auto_update, |ui| {
				ui.indent("auto_update_options", |ui| {
					ui.horizontal(|ui| {
						ui.label(egui::RichText::new("after watching").color(text_color));
						ui.add(
							egui::DragValue::new(required_percent)
								.range(1..=100)
								.suffix("%"),
						);
						ui.label(egui::RichText::new("of an episode").color(text_color));
					});

					let mut wait_for_close = true;
					ui.add_enabled(
						false,
						egui::Checkbox::new(&mut wait_for_close, "Wait for media player to close"),
					)
					.on_disabled_hover_text("Not configurable yet");
				});
			});
		});
	}
}

fn about_page(ui: &mut egui::Ui) {
	ui.heading("Azusa");
	ui.label(concat!("v", env!("CARGO_PKG_VERSION")));
	ui.label(concat!("License: ", env!("CARGO_PKG_LICENSE")));
	ui.hyperlink_to("Source code ↗", env!("CARGO_PKG_REPOSITORY"));
}
