#[derive(Debug, thiserror::Error)]
pub enum Error {
	#[error("could not start local server: {0}")]
	Bind(#[source] Box<dyn std::error::Error + Send + Sync>),
	#[error("login timed out")]
	Timeout,
	#[error("local server I/O failed: {0}")]
	Io(#[from] std::io::Error),
	#[error("AniList request failed: {0}")]
	Http(#[from] ureq::Error),
	#[error("AniList returned errors: {}", join_messages(.0))]
	GraphQl(Vec<cynic::GraphQlError>),
	#[error("AniList response had no data")]
	MissingData,
	#[error("keyring error: {0:?}")]
	Keyring(#[from] keyring::Error),
}

impl Error {
	/// Whether `AniList` rejected the credentials, so the user has to connect again.
	#[must_use]
	pub fn is_unauthorized(&self) -> bool {
		// AniList also answers 400 to malformed queries, so only the message tells them apart
		matches!(self, Self::GraphQl(errors) if errors.iter().any(|error| error.message == "Invalid token"))
	}
}

fn join_messages(errors: &[cynic::GraphQlError]) -> String {
	errors
		.iter()
		.map(ToString::to_string)
		.collect::<Vec<_>>()
		.join("; ")
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn graphql_errors_show_their_messages() {
		let error = Error::GraphQl(vec![
			cynic::GraphQlError::new("Invalid token".to_owned(), None, None, None),
			cynic::GraphQlError::new("Not Found.".to_owned(), None, None, None),
		]);
		assert_eq!(
			error.to_string(),
			"AniList returned errors: Invalid token; Not Found."
		);
	}

	#[test]
	fn only_an_invalid_token_is_unauthorized() {
		let invalid_token = Error::GraphQl(vec![cynic::GraphQlError::new(
			"Invalid token".to_owned(),
			None,
			None,
			None,
		)]);
		let not_found = Error::GraphQl(vec![cynic::GraphQlError::new(
			"Not found".to_owned(),
			None,
			None,
			None,
		)]);

		assert!(invalid_token.is_unauthorized());
		assert!(!not_found.is_unauthorized());
	}
}
