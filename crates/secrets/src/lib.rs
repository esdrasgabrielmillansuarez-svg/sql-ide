//! Almacenamiento de secretos (contraseñas de conexión).
//!
//! El trait [`SecretStore`] permite sustituir el llavero del sistema por una
//! implementación en memoria en pruebas o en entornos sin servicio de secretos.

use std::collections::HashMap;
use std::sync::Mutex;

/// Servicio bajo el que se agrupan las entradas en el llavero. Cambiarlo
/// invalida las credenciales ya guardadas, así que se mantiene estable.
pub const SERVICE: &str = "dev.sqlide.app";

#[derive(Debug, thiserror::Error)]
pub enum SecretError {
    /// No hay llavero disponible (por ejemplo, Linux sin Secret Service).
    #[error("el llavero del sistema no está disponible: {0}")]
    Unavailable(String),
    #[error("{0}")]
    Other(String),
}

pub trait SecretStore: Send + Sync {
    fn set(&self, account: &str, secret: &str) -> Result<(), SecretError>;
    fn get(&self, account: &str) -> Result<Option<String>, SecretError>;
    fn delete(&self, account: &str) -> Result<(), SecretError>;
}

/// Llavero del sistema: Keychain en macOS, Credential Manager en Windows y
/// Secret Service (zbus) en Linux.
#[derive(Debug, Clone)]
pub struct KeyringStore {
    service: String,
}

impl KeyringStore {
    pub fn new() -> Self {
        Self {
            service: SERVICE.to_string(),
        }
    }

    fn entry(&self, account: &str) -> Result<keyring::Entry, SecretError> {
        keyring::Entry::new(&self.service, account).map_err(map_error)
    }
}

impl Default for KeyringStore {
    fn default() -> Self {
        Self::new()
    }
}

impl SecretStore for KeyringStore {
    fn set(&self, account: &str, secret: &str) -> Result<(), SecretError> {
        self.entry(account)?.set_password(secret).map_err(map_error)
    }

    fn get(&self, account: &str) -> Result<Option<String>, SecretError> {
        match self.entry(account)?.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(map_error(error)),
        }
    }

    fn delete(&self, account: &str) -> Result<(), SecretError> {
        match self.entry(account)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(map_error(error)),
        }
    }
}

fn map_error(error: keyring::Error) -> SecretError {
    match error {
        keyring::Error::NoDefaultStore => {
            SecretError::Unavailable("no hay almacén de credenciales por defecto".into())
        }
        other => SecretError::Other(other.to_string()),
    }
}

/// Implementación en memoria para pruebas y para sesiones sin llavero.
#[derive(Default)]
pub struct MemorySecretStore {
    secrets: Mutex<HashMap<String, String>>,
}

impl MemorySecretStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SecretStore for MemorySecretStore {
    fn set(&self, account: &str, secret: &str) -> Result<(), SecretError> {
        self.secrets
            .lock()
            .map_err(|_| SecretError::Other("almacén de secretos bloqueado".into()))?
            .insert(account.to_string(), secret.to_string());
        Ok(())
    }

    fn get(&self, account: &str) -> Result<Option<String>, SecretError> {
        Ok(self
            .secrets
            .lock()
            .map_err(|_| SecretError::Other("almacén de secretos bloqueado".into()))?
            .get(account)
            .cloned())
    }

    fn delete(&self, account: &str) -> Result<(), SecretError> {
        self.secrets
            .lock()
            .map_err(|_| SecretError::Other("almacén de secretos bloqueado".into()))?
            .remove(account);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_store_roundtrip() {
        let store = MemorySecretStore::new();
        assert_eq!(store.get("pg").unwrap(), None);

        store.set("pg", "s3cret").unwrap();
        assert_eq!(store.get("pg").unwrap().as_deref(), Some("s3cret"));

        store.delete("pg").unwrap();
        assert_eq!(store.get("pg").unwrap(), None);
    }

    /// En un servidor sin Secret Service (CI, SSH, contenedores) el llavero no
    /// existe: la app debe recibir un error manejable, nunca un pánico.
    #[test]
    fn keyring_degrades_without_secret_service() {
        let store = KeyringStore::new();
        match store.get("sqlide-test-inexistente") {
            Ok(None) | Ok(Some(_)) => {}
            Err(SecretError::Unavailable(_)) | Err(SecretError::Other(_)) => {}
        }
    }
}
