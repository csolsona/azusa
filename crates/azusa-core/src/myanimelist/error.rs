#[derive(Debug, thiserror::Error)]
pub enum Error {
	#[error("could not start local server: {0}")]
	Bind(#[source] Box<dyn std::error::Error + Send + Sync>),
	#[error("login timed out")]
	Timeout,
	#[error("MyAnimeList authorization failed: {0}")]
	Authorization(String),
	#[error("local server I/O failed: {0}")]
	Io(#[from] std::io::Error),
	#[error("MyAnimeList request failed: {0}")]
	Http(#[from] ureq::Error),
	#[error("keyring error: {0:?}")]
	Keyring(#[from] keyring::Error),
	#[error("stored MyAnimeList credentials are invalid: {0}")]
	Json(#[from] serde_json::Error),
}

impl Error {
	/// Whether `MyAnimeList` rejected the credentials, so the user has to connect again.
	#[must_use]
	pub fn is_unauthorized(&self) -> bool {
		matches!(self, Self::Http(ureq::Error::StatusCode(401)))
	}
}
