//! Helpers for sync history. The events themselves live on the configured
//! remote (provider's `read_history` / `upload`) — this module just hosts
//! the local hostname helper that tags new events.

pub fn current_host() -> String {
    hostname::get()
        .ok()
        .and_then(|s| s.into_string().ok())
        .unwrap_or_else(|| "this device".to_string())
}
