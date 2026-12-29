//! Use cases that combine ports. Cfg-free and Tauri-free.

pub mod capture;
pub mod expiry;
pub mod files;
pub mod paste;
pub mod recognition;
pub mod retention;
pub mod settings;
pub mod sound;
pub mod stack;

/// Now as Unix milliseconds UTC (AD-4).
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}
