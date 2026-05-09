//! Detect running OrcaSlicer instances. Used by the app to gate destructive
//! local writes — Orca caches profiles in memory and (on Windows) can hold
//! files open while running.

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

/// Returns true if any process whose executable name matches OrcaSlicer is
/// currently running. Matching is case-insensitive and ignores spaces, dashes,
/// and underscores so it works across `orca-slicer.exe` (Windows installer),
/// `OrcaSlicer` (macOS .app), and `OrcaSlicer.AppImage` / `orca_slicer` on Linux.
pub fn is_orca_running() -> bool {
    let mut sys = System::new();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::new());
    sys.processes()
        .values()
        .any(|p| matches_orca(&p.name().to_string_lossy()))
}

fn matches_orca(name: &str) -> bool {
    let normalized: String = name
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-' && *c != '_')
        .flat_map(|c| c.to_lowercase())
        .collect();
    normalized.contains("orcaslicer")
}

#[cfg(test)]
mod tests {
    use super::matches_orca;

    #[test]
    fn matches_known_executable_names() {
        assert!(matches_orca("orca-slicer.exe"));
        assert!(matches_orca("OrcaSlicer"));
        assert!(matches_orca("OrcaSlicer.AppImage"));
        assert!(matches_orca("orca_slicer"));
        assert!(matches_orca("Orca Slicer"));
    }

    #[test]
    fn rejects_unrelated_processes() {
        assert!(!matches_orca("explorer.exe"));
        assert!(!matches_orca("orca"));
        assert!(!matches_orca("slicer"));
        assert!(!matches_orca("PrusaSlicer"));
    }
}
