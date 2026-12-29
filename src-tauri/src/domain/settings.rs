//! The user's settings (AD-10): defaults, limits and their stored form.

use serde::{Deserialize, Serialize};

use super::error::{CoreError, CoreResult};
use super::shortcut::{self, DEFAULT_SHORTCUT, DEFAULT_STACK_SHORTCUT};
use super::sound::SoundName;

pub const MAX_AGE_DAYS: i64 = 3_650;
pub const MAX_ITEMS: i64 = 100_000;

/// What happens to a copy that is likely a password, key or card number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Secrets {
    After1Min,
    After5Min,
    After10Min,
    After30Min,
    /// It is not stored at all.
    Never,
    /// It is kept like everything else.
    Keep,
}

impl Secrets {
    /// How long one is kept, in milliseconds, if it is deleted by itself.
    pub fn lifetime_ms(self) -> Option<i64> {
        let minutes = match self {
            Self::After1Min => 1,
            Self::After5Min => 5,
            Self::After10Min => 10,
            Self::After30Min => 30,
            Self::Never | Self::Keep => return None,
        };
        Some(minutes * 60_000)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Opens the preview panel, e.g. `CmdOrCtrl+Shift+V`.
    pub shortcut: String,
    /// Opens the Paste Stack; empty if it has no shortcut.
    pub stack_shortcut: String,
    pub launch_at_login: bool,
    /// Always paste text without its formatting.
    pub plain_text: bool,
    /// Movement when switching items and views.
    pub animations: bool,
    pub paused: bool,
    pub copy_sound: SoundName,
    pub paste_sound: SoundName,
    /// 0 to 100.
    pub volume: i64,
    pub max_age_days: i64,
    /// Pinned items are not counted.
    pub max_items: i64,
    /// App names; copies from them are never read.
    pub ignored_apps: Vec<String>,
    /// Applies to later copies only.
    pub secrets: Secrets,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            shortcut: DEFAULT_SHORTCUT.into(),
            stack_shortcut: DEFAULT_STACK_SHORTCUT.into(),
            launch_at_login: false,
            plain_text: false,
            animations: true,
            paused: false,
            copy_sound: SoundName::Chirp,
            paste_sound: SoundName::Chirp,
            volume: 60,
            max_age_days: 90,
            max_items: 5_000,
            ignored_apps: Vec::new(),
            secrets: Secrets::After1Min,
        }
    }
}

impl Settings {
    /// Checks every value; the error is a sentence for the user.
    pub fn validate(&self, mac: bool) -> CoreResult<()> {
        shortcut::validate(&self.shortcut, mac)?;
        if !self.stack_shortcut.is_empty() {
            shortcut::validate(&self.stack_shortcut, mac)?;
            if self.has_same_shortcuts(mac) {
                return Err(CoreError::Shortcut(
                    "The panel and the Paste Stack need different shortcuts.".into(),
                ));
            }
        }
        let reject = |message: &str| Err(CoreError::Settings(message.into()));
        if !(1..=MAX_AGE_DAYS).contains(&self.max_age_days) {
            return reject("Enter a number of days from 1 to 3,650.");
        }
        if !(1..=MAX_ITEMS).contains(&self.max_items) {
            return reject("Enter a number of items from 1 to 100,000.");
        }
        if !(0..=100).contains(&self.volume) {
            return reject("The volume goes from 0 to 100.");
        }
        Ok(())
    }

    /// The same keys can be written in two ways, but have one label.
    fn has_same_shortcuts(&self, mac: bool) -> bool {
        shortcut::label(&self.shortcut, mac) == shortcut::label(&self.stack_shortcut, mac)
    }

    /// Trims app names and drops empty and repeated ones.
    pub fn normalize(&mut self) {
        let mut seen = Vec::new();
        self.ignored_apps = std::mem::take(&mut self.ignored_apps)
            .into_iter()
            .map(|name| name.trim().to_string())
            .filter(|name| {
                let key = name.to_lowercase();
                let keep = !key.is_empty() && !seen.contains(&key);
                seen.push(key);
                keep
            })
            .collect();
    }

    pub fn to_json(&self) -> CoreResult<String> {
        serde_json::to_string(self)
            .map_err(|_| CoreError::Settings("The settings could not be saved.".into()))
    }

    /// Reads stored settings; missing fields get their default. `None` if the
    /// text is not valid settings.
    pub fn from_json(json: &str, mac: bool) -> Option<Self> {
        let mut settings: Self = serde_json::from_str(json).ok()?;
        // Settings from before the Paste Stack can already use its keys.
        if settings.has_same_shortcuts(mac) {
            settings.stack_shortcut.clear();
        }
        settings.validate(mac).ok()?;
        Some(settings)
    }

    /// What to use when the stored settings are unreadable: the defaults, but
    /// not capturing, because an unknown ignore list or pause may be lost.
    pub fn safe_fallback() -> Self {
        Self {
            paused: true,
            ..Self::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_the_agreed_ones_and_valid() {
        let s = Settings::default();
        s.validate(true).unwrap();
        s.validate(false).unwrap();
        assert_eq!((s.max_age_days, s.max_items, s.volume), (90, 5_000, 60));
        assert_eq!(
            (s.copy_sound, s.paste_sound),
            (SoundName::Chirp, SoundName::Chirp)
        );
        assert!(!s.paused && !s.launch_at_login && s.ignored_apps.is_empty());
        assert!(s.animations && !s.plain_text);
    }

    #[test]
    fn limits_are_checked_with_readable_errors() {
        for days in [0, -1, 3_651] {
            let s = Settings {
                max_age_days: days,
                ..Settings::default()
            };
            assert!(s.validate(true).unwrap_err().to_string().contains("3,650"));
        }
        for items in [0, -5, 100_001] {
            let s = Settings {
                max_items: items,
                ..Settings::default()
            };
            let err = s.validate(true).unwrap_err().to_string();
            assert!(err.contains("100,000"), "{err}");
        }
        let s = Settings {
            volume: 101,
            ..Settings::default()
        };
        assert!(s.validate(true).is_err());
        let edge = Settings {
            max_age_days: 3_650,
            max_items: 100_000,
            volume: 0,
            ..Settings::default()
        };
        edge.validate(true).unwrap();
    }

    #[test]
    fn json_round_trips_and_fills_in_missing_fields() {
        let s = Settings {
            paused: true,
            copy_sound: SoundName::None,
            ignored_apps: vec!["Signal".into()],
            ..Settings::default()
        };
        assert_eq!(
            Settings::from_json(&s.to_json().unwrap(), true),
            Some(s.clone())
        );
        let partial = Settings::from_json(r#"{"maxItems":7}"#, true).unwrap();
        assert_eq!(partial.max_items, 7);
        assert_eq!(partial.max_age_days, 90);
        assert!(
            partial.animations,
            "on for settings saved before it existed"
        );
        assert_eq!(partial.secrets, Secrets::After1Min, "on after the update");
    }

    #[test]
    fn secrets_setting_has_stable_names_and_times() {
        for (name, minutes) in [
            ("after1Min", Some(1)),
            ("after5Min", Some(5)),
            ("after10Min", Some(10)),
            ("after30Min", Some(30)),
            ("never", None),
            ("keep", None),
        ] {
            let json = format!(r#"{{"secrets":"{name}"}}"#);
            let settings = Settings::from_json(&json, true).unwrap();
            assert_eq!(settings.secrets.lifetime_ms(), minutes.map(|m| m * 60_000));
            assert!(
                settings
                    .to_json()
                    .unwrap()
                    .contains(&json[1..json.len() - 1])
            );
        }
    }

    #[test]
    fn invalid_stored_settings_are_refused() {
        for json in ["", "not json", r#"{"maxItems":"x"}"#, r#"{"maxItems":0}"#] {
            assert_eq!(Settings::from_json(json, true), None, "{json}");
        }
        let fallback = Settings::safe_fallback();
        assert!(fallback.paused);
        assert_eq!(fallback.max_items, 5_000);
    }

    #[test]
    fn ignored_apps_are_tidied() {
        let mut s = Settings {
            ignored_apps: vec![" Signal ".into(), "signal".into(), "".into(), "Mail".into()],
            ..Settings::default()
        };
        s.normalize();
        assert_eq!(s.ignored_apps, ["Signal", "Mail"]);
    }

    #[test]
    fn two_shortcuts_never_share_their_keys() {
        let taken = Settings {
            shortcut: "Cmd+Shift+KeyC".into(),
            ..Settings::default()
        };
        assert!(taken.validate(true).is_err());
        // Stored before there was a Paste Stack: the panel keeps its keys.
        let old = r#"{"shortcut":"Cmd+Shift+KeyC"}"#;
        let settings = Settings::from_json(old, true).unwrap();
        assert_eq!(settings.shortcut, "Cmd+Shift+KeyC");
        assert_eq!(settings.stack_shortcut, "");
    }
}
