use keyring::Entry;

use crate::myanimelist::{Credentials, Error};

const SERVICE: &str = "azusa";
const USER: &str = "myanimelist";

/// Stores the credentials in the system keyring.
///
/// # Errors
/// [`Error::Keyring`] if the keyring is unavailable or rejects the write.
pub fn save_credentials(credentials: &Credentials) -> Result<(), Error> {
	let json = serde_json::to_string(credentials)?;
	entry()?.set_password(&json)?;
	Ok(())
}

/// Loads the credentials stored in the system keyring.
///
/// # Errors
/// [`Error::Keyring`] if the keyring is unavailable or the read fails,
/// [`Error::Json`] if the stored credentials can't be parsed.
pub fn load_credentials() -> Result<Option<Credentials>, Error> {
	match entry()?.get_password() {
		Ok(json) => Ok(Some(serde_json::from_str(&json)?)),
		Err(keyring::Error::NoEntry) => Ok(None),
		Err(err) => Err(err.into()),
	}
}

/// Deletes the credentials stored in the system keyring.
///
/// # Errors
/// [`Error::Keyring`] if the keyring is unavailable or rejects the deletion.
pub fn delete_credentials() -> Result<(), Error> {
	match entry()?.delete_credential() {
		Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
		Err(err) => Err(err.into()),
	}
}

fn entry() -> keyring::Result<Entry> {
	Entry::new(SERVICE, USER)
}
