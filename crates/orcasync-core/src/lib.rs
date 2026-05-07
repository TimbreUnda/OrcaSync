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

impl ProfileKind {
    /// Subdirectory name used by OrcaSync's *remote* / backup layout. Stable
    /// on-disk identifier we control.
    pub fn dir(self) -> &'static str {
        match self {
            ProfileKind::Printer => "printer",
            ProfileKind::Filament => "filament",
            ProfileKind::Process => "process",
        }
    }

    /// Subdirectory name OrcaSlicer itself uses inside `<user>/<profile>/`.
    /// Note printers live under `machine/`, not `printer/`.
    pub fn orca_dir(self) -> &'static str {
        match self {
            ProfileKind::Printer => "machine",
            ProfileKind::Filament => "filament",
            ProfileKind::Process => "process",
        }
    }

    pub fn from_dir(s: &str) -> Option<Self> {
        match s {
            "printer" => Some(ProfileKind::Printer),
            "filament" => Some(ProfileKind::Filament),
            "process" => Some(ProfileKind::Process),
            _ => None,
        }
    }

    pub const ALL: [ProfileKind; 3] = [
        ProfileKind::Printer,
        ProfileKind::Filament,
        ProfileKind::Process,
    ];
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    /// Stable identifier. For filesystem-backed providers this is the file
    /// stem (filename without `.json`).
    pub id: String,
    pub kind: ProfileKind,
    pub name: String,
    pub vendor: Option<String>,
    /// Raw OrcaSlicer JSON profile body.
    pub body: serde_json::Value,
    /// Hex-encoded SHA-256 of the canonicalized body.
    pub content_hash: String,
}

impl Profile {
    /// Path-relative location within a provider root: e.g. `printer/foo.json`.
    pub fn relative_path(&self) -> String {
        format!("{}/{}.json", self.kind.dir(), self.id)
    }

    /// Build a `Profile` from a parsed JSON body, recomputing the hash and
    /// best-effort name extraction.
    pub fn from_body(
        id: String,
        kind: ProfileKind,
        body: serde_json::Value,
    ) -> Result<Self, CoreError> {
        let name = body
            .get("name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_owned())
            .unwrap_or_else(|| id.clone());
        let vendor = body
            .get("vendor")
            .and_then(|v| v.as_str())
            .map(|s| s.to_owned());
        let content_hash = hash_body(&body)?;
        Ok(Self {
            id,
            kind,
            name,
            vendor,
            body,
            content_hash,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProfileSet {
    pub profiles: Vec<Profile>,
}

impl ProfileSet {
    pub fn manifest(&self) -> Manifest {
        let entries = self
            .profiles
            .iter()
            .map(|p| ManifestEntry {
                id: p.id.clone(),
                kind: p.kind,
                path: p.relative_path(),
                content_hash: p.content_hash.clone(),
            })
            .collect();
        Manifest {
            schema_version: MANIFEST_SCHEMA_VERSION,
            generated_at: chrono::Utc::now(),
            entries,
        }
    }
}

pub const MANIFEST_SCHEMA_VERSION: u32 = 1;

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

/// Three-way diff between a local and a remote manifest, keyed by
/// `(kind, id)`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ManifestDiff {
    /// Present only locally — should be pushed.
    pub local_only: Vec<ManifestEntry>,
    /// Present only on the remote — should be pulled.
    pub remote_only: Vec<ManifestEntry>,
    /// Present on both with different hashes — conflict.
    pub conflicting: Vec<(ManifestEntry, ManifestEntry)>,
}

impl Manifest {
    pub fn diff(&self, remote: &Manifest) -> ManifestDiff {
        use std::collections::HashMap;
        let key = |e: &ManifestEntry| (e.kind, e.id.clone());
        let mut local_map: HashMap<_, _> =
            self.entries.iter().map(|e| (key(e), e.clone())).collect();
        let mut diff = ManifestDiff::default();
        for r in &remote.entries {
            let k = key(r);
            match local_map.remove(&k) {
                None => diff.remote_only.push(r.clone()),
                Some(l) if l.content_hash == r.content_hash => {}
                Some(l) => diff.conflicting.push((l, r.clone())),
            }
        }
        diff.local_only.extend(local_map.into_values());
        diff
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_is_stable_under_key_order() {
        let a: serde_json::Value = serde_json::from_str(r#"{"a":1,"b":2}"#).unwrap();
        let b: serde_json::Value = serde_json::from_str(r#"{"b":2,"a":1}"#).unwrap();
        // serde_json::Value preserves no key order in object representation,
        // but to_vec emits in a deterministic order — this still locks behavior.
        assert_eq!(hash_body(&a).unwrap(), hash_body(&b).unwrap());
    }

    #[test]
    fn manifest_diff_classifies() {
        let mk = |id: &str, hash: &str| ManifestEntry {
            id: id.into(),
            kind: ProfileKind::Printer,
            path: format!("printer/{id}.json"),
            content_hash: hash.into(),
        };
        let local = Manifest {
            schema_version: 1,
            generated_at: chrono::Utc::now(),
            entries: vec![mk("a", "1"), mk("b", "2"), mk("c", "3")],
        };
        let remote = Manifest {
            schema_version: 1,
            generated_at: chrono::Utc::now(),
            entries: vec![mk("a", "1"), mk("b", "X"), mk("d", "4")],
        };
        let d = local.diff(&remote);
        assert_eq!(d.local_only.len(), 1);
        assert_eq!(d.remote_only.len(), 1);
        assert_eq!(d.conflicting.len(), 1);
    }
}
