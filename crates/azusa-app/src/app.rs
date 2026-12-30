use std::{collections::HashMap, sync::mpsc};

use azusa_core::{
	anilist::{self, AccessToken, Session},
	anime::{AniListId, ListEntry},
	library::{self, LocalEpisode},
};
use eframe::egui::{self, util::IdTypeMap};

use crate::{
	account::{self, Account, SyncOutcome},
	config::Config,
	error::Error,
	task,
	ui::{
		anime_info,
		settings::{self, Settings},
		sidebar::{self, View},
		statusbar::{self, Status},
		style, toolbar,
	},
};

#[derive(Default)]
pub struct AzusaApp {
	auth: AuthState,
	/// Kept apart from `library` so the previous results stay visible while rescanning.
	scan: Option<mpsc::Receiver<Vec<LocalEpisode>>>,
	library: LibraryState,
	settings: Settings,
	config: Config,
	status: Option<Status>,
}

impl AzusaApp {
	pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
		let ctx = &cc.egui_ctx;
		let mut app = Self::default();

		if let Some(storage) = cc.storage
			&& let Some(config) = eframe::get_value(storage, eframe::APP_KEY)
		{
			app.config = config;
		}

		// egui remembers scroll positions between sessions, but the lists should open at the top.
		ctx.data_mut(IdTypeMap::remove_by_type::<egui::scroll_area::State>);
		style::apply_default_styles(ctx);
		egui_extras::install_image_loaders(ctx);

		app.start_scan(ctx);

		match anilist::load_token() {
			Ok(Some(token)) => app.spawn_session(ctx, move || Ok(token)),
			Ok(None) => {}
			Err(error) => app.auth = AuthState::Failed(error),
		}
		app
	}

	fn set_status(&mut self, status: Status) {
		match &status {
			Status::Error(error) => log::warn!("{error}"),
			other => log::info!("{other:?}"),
		}
		self.status = Some(status);
	}

	/// Applies the results of background work to the app state.
	fn poll(&mut self, ctx: &egui::Context) {
		if let AuthState::Waiting(rx) = &self.auth
			&& let Ok(result) = rx.try_recv()
		{
			self.auth = match result {
				Ok((session, entries)) => AuthState::LoggedIn(Account::new(ctx, session, entries)),
				Err(error) => AuthState::Failed(error),
			};
		}

		if let Some(rx) = &self.scan
			&& let Ok(episodes) = rx.try_recv()
		{
			self.library = LibraryState::Scanned(episodes);
			self.scan = None;
		}

		if let AuthState::LoggedIn(account) = &mut self.auth
			&& let Some(outcome) = account.poll_sync()
		{
			match outcome {
				SyncOutcome::ListsReloaded => {
					self.start_scan(ctx);
					self.set_status(Status::Synced);
				}
				SyncOutcome::Status(status) => self.set_status(status),
			}
		}

		if let AuthState::LoggedIn(account) = &mut self.auth {
			account.poll_playback(
				&self.config.playback.progress_update,
				&self.config.library.aliases,
			);
		}

		if let AuthState::LoggedIn(account) = &mut self.auth
			&& let Some(status) = account.poll_mal_login()
		{
			self.set_status(status);
		}

		if let AuthState::LoggedIn(Account { entries, .. }) = &self.auth
			&& let LibraryState::Scanned(episodes) = &mut self.library
		{
			let episodes = std::mem::take(episodes);
			let matched = library::match_library(entries, &self.config.library.aliases, episodes);

			let total_episodes: usize = matched.values().map(Vec::len).sum();
			let total_anime: usize = matched.len();

			// Don't replace the result of a sync or an error that came up during the scan
			if matches!(self.status, Some(Status::Scanning)) {
				self.set_status(Status::Scanned {
					episodes: total_episodes,
				});
			}

			log::info!("{total_episodes} episodes matched across {total_anime} anime");

			self.library = LibraryState::Matched(matched);
		}
	}

	/// Spawns the loopback server in a background thread and opens the browser.
	fn start_login(&mut self, ctx: &egui::Context) {
		let server = match anilist::LoginServer::bind() {
			Ok(server) => server,
			Err(error) => {
				self.auth = AuthState::Failed(error);
				return;
			}
		};

		ctx.open_url(egui::OpenUrl::new_tab(server.authorize_url()));

		self.spawn_session(ctx, move || server.wait_for_token());
	}

	/// Deletes the `AniList` session and goes back to the login screen.
	fn log_out(&mut self, ctx: &egui::Context) -> Result<(), anilist::Error> {
		anilist::delete_token()?;
		self.auth = AuthState::LoggedOut;
		// Rescan so a different account gets fresh matches
		self.start_scan(ctx);
		Ok(())
	}

	/// Fetches the session and lists in a background thread, using the token from `get_token`.
	fn spawn_session(
		&mut self,
		ctx: &egui::Context,
		get_token: impl FnOnce() -> Result<AccessToken, anilist::Error> + Send + 'static,
	) {
		self.auth = AuthState::Waiting(task::spawn(ctx, move || {
			get_token().and_then(Session::start).and_then(|session| {
				anilist::save_token(&session.token)?;

				let entries = session.anime_lists()?;

				Ok((session, entries))
			})
		}));
	}

	/// Shows the settings window and handles its actions. Returns true if the library folders changed.
	fn show_settings(&mut self, ui: &mut egui::Ui) -> bool {
		let (anilist_name, mal) = match &self.auth {
			AuthState::LoggedIn(account) => {
				(Some(account.session.user.name.as_str()), Some(&account.mal))
			}
			_ => (None, None),
		};

		let action = self.settings.show(ui, &mut self.config, anilist_name, mal);

		let AuthState::LoggedIn(account) = &mut self.auth else {
			return matches!(action, Some(settings::Action::FoldersChanged));
		};

		let result = match action {
			Some(settings::Action::FoldersChanged) => return true,
			Some(settings::Action::LogOutAniList) => {
				self.log_out(ui.ctx()).map_err(Error::AniListLogOut)
			}
			Some(settings::Action::ConnectMal) => {
				account.connect_mal(ui.ctx()).map_err(Error::MalLogin)
			}
			Some(settings::Action::DisconnectMal) => {
				account.disconnect_mal().map_err(Error::MalDisconnect)
			}
			None => Ok(()),
		};

		if let Err(error) = result {
			self.set_status(Status::Error(error));
		}
		false
	}

	/// Saves the config right away and rescans, so matches follow the new folders or aliases.
	fn library_config_changed(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
		if let Some(storage) = frame.storage_mut() {
			eframe::App::save(self, storage);
			storage.flush();
		}

		self.start_scan(ctx);
	}

	/// Scans the library folders in a background thread.
	fn start_scan(&mut self, ctx: &egui::Context) {
		self.set_status(Status::Scanning);

		let folders = self.config.library.folders.clone();

		self.scan = Some(task::spawn(ctx, move || {
			let mut episodes = Vec::new();

			for folder in &folders {
				match library::scan(folder) {
					Ok(found) => episodes.extend(found),
					Err(error) => log::warn!("skipping folder {}: {error}", folder.display()),
				}
			}

			episodes
		}));
	}
}

impl eframe::App for AzusaApp {
	fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
		self.poll(ui.ctx());

		let action = if let AuthState::LoggedIn(account) = &mut self.auth {
			let action = toolbar::show(ui, &account.session.user, &account.mal);

			statusbar::show(ui, self.status.as_ref());

			sidebar::show(ui, &mut account.view);

			action
		} else {
			None
		};

		match action {
			Some(toolbar::Action::Sync) => {
				if let AuthState::LoggedIn(account) = &self.auth {
					account.sync.reload();
					self.set_status(Status::Syncing);
				}
			}
			Some(toolbar::Action::Scan) => self.start_scan(ui.ctx()),
			Some(toolbar::Action::OpenSettings) => self.settings.open = true,
			Some(toolbar::Action::ManageAccounts) => self.settings.open_accounts(),
			None => {}
		}

		let list_open =
			matches!(&self.auth, AuthState::LoggedIn(account) if account.view == View::AnimeList);
		let margin = if list_open { 0 } else { 8 };
		let panel_frame = egui::Frame::central_panel(ui.style()).inner_margin(margin);

		let mut aliases_changed = false;

		egui::CentralPanel::default()
			.frame(panel_frame)
			.show(ui, |ui| match &mut self.auth {
				AuthState::LoggedOut => {
					if ui.button("AniList login").clicked() {
						self.start_login(ui.ctx());
					}
				}
				AuthState::Waiting(_) => {
					ui.horizontal(|ui| {
						ui.spinner();
						ui.label("Waiting for the browser…");
					});
				}
				AuthState::LoggedIn(account) => match &mut account.view {
					View::AnimeList => {
						account.anime_list_view(
							ui,
							self.library.matched(),
							&self.config.anime_list,
						);
					}
					View::NowPlaying => {
						account.now_playing_view(
							ui,
							self.library.matched(),
							&self.config.playback.progress_update,
						);
					}
					View::AnimeInfo(page) => {
						let anime_id = page.anime_id;
						let entry = account::find_entry(&account.entries, anime_id);

						match anime_info::show(ui, page, entry, &self.config.library.aliases) {
							Some(anime_info::Action::Back) => account.view = View::AnimeList,
							Some(anime_info::Action::AddAlias(title)) => {
								self.config.library.aliases.insert(title, anime_id);
								aliases_changed = true;
							}
							Some(anime_info::Action::RemoveAlias(title)) => {
								self.config.library.aliases.remove(&title);
								aliases_changed = true;
							}
							None => {}
						}
					}
				},
				AuthState::Failed(error) => {
					let (message, button) = if error.is_unauthorized() {
						(
							"Your AniList session has expired. Log in again to continue".to_owned(),
							"Log in",
						)
					} else {
						(error.to_string(), "Retry")
					};

					ui.colored_label(ui.visuals().error_fg_color, message);

					if ui.button(button).clicked() {
						self.start_login(ui.ctx());
					}
				}
			});

		let folders_changed = self.show_settings(ui);

		if folders_changed || aliases_changed {
			self.library_config_changed(ui.ctx(), frame);
		}
	}

	fn save(&mut self, storage: &mut dyn eframe::Storage) {
		eframe::set_value(storage, eframe::APP_KEY, &self.config);
	}
}

#[derive(Default)]
enum AuthState {
	#[default]
	LoggedOut,
	Waiting(mpsc::Receiver<Result<(Session, Vec<ListEntry>), anilist::Error>>),
	LoggedIn(Account),
	Failed(anilist::Error),
}

#[derive(Default)]
enum LibraryState {
	#[default]
	NotScanned,
	Scanned(Vec<LocalEpisode>),
	Matched(HashMap<AniListId, Vec<LocalEpisode>>),
}

impl LibraryState {
	/// The matched episodes, if the scan has finished.
	fn matched(&self) -> Option<&HashMap<AniListId, Vec<LocalEpisode>>> {
		match self {
			Self::Matched(episodes) => Some(episodes),
			_ => None,
		}
	}
}
