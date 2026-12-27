use keyring::Entry;

use crate::myanimelist::{Error, Session};

const SERVICE: &str = "azusa";
const USER: &str = "myanimelist";

/// Stores the session in the system keyring.
///
/// # Errors
/// [`Error::Keyring`] if the keyring is unavailable or rejects the write.
pub fn save_session(session: &Session) -> Result<(), Error> {
	let json = serde_json::to_string(session)?;
	entry()?.set_password(&json)?;
	Ok(())
}

/// Loads the session stored in the system keyring.
///
/// # Errors
/// [`Error::Keyring`] if the keyring is unavailable or the read fails,
/// [`Error::Json`] if the stored session can't be parsed.
pub fn load_session() -> Result<Option<Session>, Error> {
	match entry()?.get_password() {
		Ok(json) => Ok(Some(serde_json::from_str(&json)?)),
		Err(keyring::Error::NoEntry) => Ok(None),
		Err(error) => Err(error.into()),
	}
}

/// Deletes the session stored in the system keyring.
///
/// # Errors
/// [`Error::Keyring`] if the keyring is unavailable or rejects the deletion.
pub fn delete_session() -> Result<(), Error> {
	match entry()?.delete_credential() {
		Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
		Err(error) => Err(error.into()),
	}
}

fn entry() -> keyring::Result<Entry> {
	Entry::new(SERVICE, USER)
}
