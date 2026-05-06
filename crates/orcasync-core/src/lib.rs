//! Core domain types for OrcaSync.
//!
//! No I/O lives here — only pure data structures, hashing, and conflict logic
//! shared across providers and the Tauri shell.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProfileKind {
    Printer,
    Filament,
    Process,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    pub kind: ProfileKind,
    pub name: String,
    pub vendor: Option<String>,
    /// Raw OrcaSlicer JSON profile body.
    pub body: serde_json::Value,
    /// Hex-encoded SHA-256 of the canonicalized body.
    pub content_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProfileSet {
    pub profiles: Vec<Profile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub schema_version: u32,
    pub generated_at: chrono::DateTime<chrono::Utc>,
    pub entries: Vec<ManifestEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestEntry {
    pub id: String,
    pub kind: ProfileKind,
    pub path: String,
    pub content_hash: String,
}

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("serde: {0}")]
    Serde(#[from] serde_json::Error),
}

/// SHA-256 over canonical JSON of the profile body.
pub fn hash_body(body: &serde_json::Value) -> Result<String, CoreError> {
    use sha2::{Digest, Sha256};
    let canon = serde_json::to_vec(body)?;
    let digest = Sha256::digest(&canon);
    Ok(hex_lower(&digest))
}

fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}
