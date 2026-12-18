//! Secure storage for the Discord bot token.
//!
//! The application never writes the token to settings.json, the Proof Folder,
//! or the activity log. Tests use [`MemoryCredentialStore`] instead of a real
//! desktop credential service.

use std::sync::{Arc, Mutex};

pub const SERVICE: &str = "warehouse-delivery-proof";
pub const USERNAME: &str = "discord-bot-token";

pub trait CredentialStore: Send + Sync {
    fn get(&self) -> Result<Option<String>, String>;
    fn set(&self, token: &str) -> Result<(), String>;
    fn delete(&self) -> Result<(), String>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct KeyringCredentialStore;

impl CredentialStore for KeyringCredentialStore {
    fn get(&self) -> Result<Option<String>, String> {
        let entry = keyring::Entry::new(SERVICE, USERNAME).map_err(|e| e.to_string())?;
        match entry.get_password() {
            Ok(token) => Ok(Some(token)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    }

    fn set(&self, token: &str) -> Result<(), String> {
        let entry = keyring::Entry::new(SERVICE, USERNAME).map_err(|e| e.to_string())?;
        entry.set_password(token).map_err(|e| e.to_string())
    }

    fn delete(&self) -> Result<(), String> {
        let entry = keyring::Entry::new(SERVICE, USERNAME).map_err(|e| e.to_string())?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(error.to_string()),
        }
    }
}

#[derive(Clone, Default)]
pub struct MemoryCredentialStore {
    token: Arc<Mutex<Option<String>>>,
}

impl MemoryCredentialStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl CredentialStore for MemoryCredentialStore {
    fn get(&self) -> Result<Option<String>, String> {
        Ok(self.token.lock().unwrap_or_else(|e| e.into_inner()).clone())
    }

    fn set(&self, token: &str) -> Result<(), String> {
        *self.token.lock().unwrap_or_else(|e| e.into_inner()) = Some(token.to_owned());
        Ok(())
    }

    fn delete(&self) -> Result<(), String> {
        *self.token.lock().unwrap_or_else(|e| e.into_inner()) = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_store_round_trips_and_deletes() {
        let store = MemoryCredentialStore::new();
        assert_eq!(store.get().unwrap(), None);
        store.set("test-token").unwrap();
        assert_eq!(store.get().unwrap().as_deref(), Some("test-token"));
        store.delete().unwrap();
        assert_eq!(store.get().unwrap(), None);
    }
}
