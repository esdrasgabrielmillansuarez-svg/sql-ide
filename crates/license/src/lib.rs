#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LicenseStatus {
    Unlicensed,
    Pro,
    Team,
    Enterprise,
}

pub struct LicenseInfo {
    pub status: LicenseStatus,
    pub seats: u32,
    pub expires_at: Option<String>,
}

/// Verificación offline de una licencia firmada con Ed25519.
///
/// TODO: embeber la clave pública y verificar la firma con `ed25519-dalek`.
/// El servidor solo emite y renueva; la app no necesita conexión para validar.
pub fn verify(_key: &str) -> LicenseInfo {
    LicenseInfo {
        status: LicenseStatus::Unlicensed,
        seats: 0,
        expires_at: None,
    }
}
