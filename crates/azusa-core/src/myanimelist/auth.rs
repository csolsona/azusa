use std::{
	fmt::Write,
	time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use tiny_http::{Response, Server};

use crate::myanimelist::Error;

const CLIENT_ID: &str = "03981e394259bd98946638ef47a68e2d";

/// Refresh this long before expiry (the refresh token lives about as long as the access token for whatever reason).
const REFRESH_MARGIN_SECS: u64 = 7 * 24 * 60 * 60;

/// PKCE verifier. With the `plain` method it doubles as the code challenge.
struct CodeVerifier(String);

impl CodeVerifier {
	fn new() -> Self {
		let mut bytes = [0u8; 32];
		getrandom::fill(&mut bytes).expect("the OS random number generator should be available");
		Self(
			bytes
				.into_iter()
				.fold(String::with_capacity(64), |mut hex, byte| {
					write!(hex, "{byte:02x}").expect("writing to a String never fails");
					hex
				}),
		)
	}
}

/// Response of the token endpoint, for both the code exchange and a refresh.
#[derive(Deserialize)]
struct TokenResponse {
	access_token: String,
	refresh_token: String,
	/// Seconds until `access_token` expires.
	expires_in: u64,
}

/// `MyAnimeList` credentials, stored in the keyring.
#[derive(Serialize, Deserialize)]
pub struct Credentials {
	pub(super) access_token: String,
	pub(super) refresh_token: String,
	/// Unix timestamp, in seconds, when `access_token` expires.
	pub(super) expires_at: u64,
}

impl From<TokenResponse> for Credentials {
	fn from(response: TokenResponse) -> Self {
		Self {
			access_token: response.access_token,
			refresh_token: response.refresh_token,
			expires_at: unix_now() + response.expires_in,
		}
	}
}

impl Credentials {
	/// Gets a new access token with the refresh token.
	///
	/// # Errors
	/// [`Error::Http`] if the request fails or `MyAnimeList` rejects it,
	/// for example when the refresh token has expired too.
	pub fn refresh(&self) -> Result<Self, Error> {
		request_token(&[
			("client_id", CLIENT_ID),
			("grant_type", "refresh_token"),
			("refresh_token", self.refresh_token.as_str()),
		])
		.map(Self::from)
	}

	/// Whether the access token expires within [`REFRESH_MARGIN_SECS`] and should be refreshed.
	#[must_use]
	pub fn expires_soon(&self) -> bool {
		unix_now() + REFRESH_MARGIN_SECS >= self.expires_at
	}
}

/// Local HTTP server listening on the `MyAnimeList` redirect URL.
pub struct LoginServer {
	server: Server,
	// The token exchange must send the same verifier the authorization URL used.
	verifier: CodeVerifier,
}

impl LoginServer {
	/// Binds the local server so the browser redirect has somewhere to land.
	///
	/// # Errors
	/// [`Error::Bind`] if port 27279 is taken.
	pub fn bind() -> Result<Self, Error> {
		// Must match the redirect URL registered in the MyAnimeList app settings.
		let server = Server::http("127.0.0.1:27279").map_err(Error::Bind)?;
		Ok(Self {
			server,
			verifier: CodeVerifier::new(),
		})
	}

	/// Builds the `MyAnimeList` OAuth authorization URL, using `plain` PKCE.
	#[must_use]
	pub fn authorize_url(&self) -> String {
		format!(
			"https://myanimelist.net/v1/oauth2/authorize?response_type=code&client_id={CLIENT_ID}&code_challenge={}&code_challenge_method=plain",
			self.verifier.0
		)
	}

	/// Blocks until the browser login finishes, then exchanges the code for credentials.
	///
	/// # Errors
	/// [`Error::Timeout`] after 5 minutes without login,
	/// [`Error::Io`] if the local server fails,
	/// [`Error::Authorization`] if the user denies access,
	/// [`Error::Http`] if `MyAnimeList` rejects the code.
	pub fn wait_for_credentials(&self) -> Result<Credentials, Error> {
		let code = self.wait_for_code()?;
		self.exchange_code(&code).map(Credentials::from)
	}

	/// Blocks until the browser delivers the authorization code.
	///
	/// # Errors
	/// [`Error::Timeout`] after 5 minutes without login,
	/// [`Error::Io`] if the local server fails,
	/// [`Error::Authorization`] if the user denies access.
	fn wait_for_code(&self) -> Result<String, Error> {
		loop {
			let Some(request) = self.server.recv_timeout(Duration::from_secs(300))? else {
				return Err(Error::Timeout);
			};

			if let Some(code) = callback_param(request.url(), "code") {
				// The code is already received; failing to show the confirmation page shouldn't fail the login.
				let _ = request.respond(Response::from_string(
					"Login complete, you can close this tab.",
				));
				return Ok(code);
			}

			if let Some(error) = callback_param(request.url(), "error") {
				let _ = request.respond(Response::from_string(
					"Login cancelled, you can close this tab.",
				));
				return Err(Error::Authorization(error));
			}

			request.respond(Response::from_string("Not found").with_status_code(404))?;
		}
	}

	fn exchange_code(&self, code: &str) -> Result<TokenResponse, Error> {
		request_token(&[
			("client_id", CLIENT_ID),
			("grant_type", "authorization_code"),
			("code", code),
			("code_verifier", self.verifier.0.as_str()),
		])
	}
}

/// Posts a form to the token endpoint, for both the code exchange and a refresh.
fn request_token(form: &[(&str, &str)]) -> Result<TokenResponse, Error> {
	let response = ureq::post("https://myanimelist.net/v1/oauth2/token")
		.send_form(form.iter().copied())?
		.body_mut()
		.read_json()?;

	Ok(response)
}

// /callback?code=def502... or /callback?&error=access_denied&message=...
fn callback_param(path: &str, name: &str) -> Option<String> {
	path.strip_prefix("/callback?")?
		.split('&')
		.find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))
		.filter(|value| !value.is_empty())
		.map(str::to_owned)
}

fn unix_now() -> u64 {
	SystemTime::now()
		.duration_since(UNIX_EPOCH)
		.expect("the system clock should be after 1970")
		.as_secs()
}

#[cfg(test)]
mod tests {
	use crate::myanimelist::{Session, load_session, save_session};

	use super::*;

	#[test]
	fn verifier_is_64_hex_chars() {
		let verifier = CodeVerifier::new();
		assert_eq!(verifier.0.len(), 64);
		assert!(verifier.0.chars().all(|char| char.is_ascii_hexdigit()));
	}

	#[test]
	fn parses_code_from_callback() {
		assert_eq!(
			callback_param("/callback?code=abc", "code").as_deref(),
			Some("abc")
		);
	}

	#[test]
	fn parses_code_in_any_position() {
		assert_eq!(
			callback_param("/callback?state=xyz&code=abc", "code").as_deref(),
			Some("abc")
		);
	}

	#[test]
	fn parses_error_from_denied_login() {
		let path = "/callback?&error=access_denied&message=The+resource+owner+or+authorization+server+denied+the+request.&hint=The+user+denied+the+request";
		assert_eq!(
			callback_param(path, "error").as_deref(),
			Some("access_denied")
		);
		assert!(callback_param(path, "code").is_none());
	}

	#[test]
	fn rejects_missing_code() {
		assert!(callback_param("/callback?state=xyz", "code").is_none());
	}

	#[test]
	fn rejects_empty_code() {
		assert!(callback_param("/callback?code=&state=xyz", "code").is_none());
	}

	#[test]
	fn rejects_other_paths() {
		assert!(callback_param("/callback", "code").is_none());
		assert!(callback_param("/favicon.ico", "code").is_none());
	}

	#[test]
	#[ignore = "manual: needs a browser login"]
	fn manual_login() {
		let server = LoginServer::bind().expect("port should be free");
		println!("{}", server.authorize_url());

		let credentials = server.wait_for_credentials().expect("login should succeed");
		let session = Session::start(credentials).expect("MyAnimeList should return the user");

		save_session(&session).expect("keyring should accept the write");
		let loaded = load_session()
			.expect("keyring should be readable")
			.expect("session should be stored");

		assert_eq!(loaded.user.name, session.user.name);
	}

	#[test]
	#[ignore = "manual: needs stored credentials"]
	fn manual_refresh() {
		let mut session = load_session()
			.expect("keyring should be readable")
			.expect("run manual_login first");

		session.credentials = session
			.credentials
			.refresh()
			.expect("MyAnimeList should refresh the token");

		save_session(&session).expect("keyring should accept the write");
	}
}
