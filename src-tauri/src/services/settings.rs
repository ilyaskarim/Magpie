//! The one in-memory owner of the settings (AD-10).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError, RwLock};

use super::capture::lock;
use crate::domain::error::CoreResult;
use crate::domain::{CoreError, Settings, shortcut};
use crate::ports::Store;

/// Applies settings that live outside Magpie: the global shortcut and launch
/// at login.
pub trait SettingsEffects {
    /// Moves the system from `old` to `new`. On an error everything must be
    /// as it was with `old`.
    fn apply(&self, old: &Settings, new: &Settings) -> CoreResult<()>;
}

pub struct SettingsService {
    current: RwLock<Settings>,
    /// Held for a whole update, so updates never interleave.
    updating: Mutex<()>,
    /// The user's limits could not be loaded, so nothing may be deleted by
    /// the default ones.
    limits_unknown: AtomicBool,
    mac: bool,
}

impl SettingsService {
    pub fn new(settings: Settings, mac: bool) -> Self {
        Self {
            current: RwLock::new(settings),
            updating: Mutex::new(()),
            limits_unknown: AtomicBool::new(false),
            mac,
        }
    }

    /// Loads the stored settings. Unreadable ones are replaced in memory by
    /// the defaults with capture paused; the contents are never logged.
    pub fn load<S: Store + ?Sized>(store: &Mutex<S>, mac: bool) -> Self {
        // Bound first so the store lock is released before parsing.
        let stored = lock(store).load_settings();
        let settings = match stored {
            Ok(None) => Some(Settings::default()),
            Ok(Some(json)) => {
                let settings = Settings::from_json(&json, mac);
                if settings.is_none() {
                    eprintln!(
                        "the stored settings are unreadable; using defaults with capture paused"
                    );
                }
                settings
            }
            Err(e) => {
                eprintln!("could not load settings: {e}; using defaults with capture paused");
                None
            }
        };
        let limits_unknown = settings.is_none();
        Self {
            limits_unknown: AtomicBool::new(limits_unknown),
            ..Self::new(settings.unwrap_or_else(Settings::safe_fallback), mac)
        }
    }

    /// The settings to trim history by, or `None` while the user's limits are
    /// unknown: then nothing may be trimmed.
    pub fn for_retention(&self) -> Option<Settings> {
        (!self.limits_unknown.load(Ordering::SeqCst)).then(|| self.snapshot())
    }

    pub fn snapshot(&self) -> Settings {
        self.current
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Validates the changed settings, applies their effects, stores them and
    /// only then makes them current. On any error the previous settings stay
    /// in force. Returns the settings before and after.
    ///
    /// Must not run on the main thread: `effects` may wait for it.
    pub fn update<S: Store + ?Sized>(
        &self,
        store: &Mutex<S>,
        effects: &dyn SettingsEffects,
        change: impl FnOnce(&mut Settings),
    ) -> CoreResult<(Settings, Settings)> {
        let _updating = self.updating.lock().unwrap_or_else(PoisonError::into_inner);
        let old = self.snapshot();
        let mut new = old.clone();
        change(&mut new);
        new.normalize();
        if new == old {
            return Ok((old, new));
        }
        new.validate(self.mac)
            .and_then(|()| effects.apply(&old, &new))
            .map_err(|e| {
                if old.shortcut == new.shortcut {
                    e
                } else {
                    self.name_kept_shortcut(e, &old)
                }
            })?;
        let saved = new
            .to_json()
            .and_then(|json| lock(store).save_settings(&json));
        if let Err(e) = saved {
            if let Err(undo) = effects.apply(&new, &old) {
                eprintln!("could not undo a settings change: {undo}");
            }
            return Err(e);
        }
        *self.current.write().unwrap_or_else(PoisonError::into_inner) = new.clone();
        if (old.max_age_days, old.max_items) != (new.max_age_days, new.max_items) {
            self.limits_unknown.store(false, Ordering::SeqCst);
        }
        Ok((old, new))
    }

    /// Stores what is already true outside Magpie, without applying anything.
    /// Returns whether that was a change.
    pub fn adopt<S: Store + ?Sized>(
        &self,
        store: &Mutex<S>,
        change: impl FnOnce(&mut Settings),
    ) -> CoreResult<bool> {
        struct Nothing;
        impl SettingsEffects for Nothing {
            fn apply(&self, _old: &Settings, _new: &Settings) -> CoreResult<()> {
                Ok(())
            }
        }
        let (old, new) = self.update(store, &Nothing, change)?;
        Ok(old != new)
    }

    fn name_kept_shortcut(&self, e: CoreError, old: &Settings) -> CoreError {
        match e {
            CoreError::Shortcut(message) => CoreError::Shortcut(format!(
                "{message} Your shortcut is still {}.",
                shortcut::label(&old.shortcut, self.mac)
            )),
            other => other,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::ports::store::fakes::MemoryStore;

    #[test]
    fn adopting_a_change_made_elsewhere_stores_it_once() {
        let store = Mutex::new(MemoryStore::default());
        let service = SettingsService::new(Settings::default(), true);
        let on = |s: &mut Settings| s.launch_at_login = true;
        assert!(service.adopt(&store, on).unwrap());
        assert!(service.snapshot().launch_at_login);
        assert!(lock(&store).settings.is_some());
        assert!(!service.adopt(&store, on).unwrap());
    }

    /// Records the shortcuts it moved between.
    #[derive(Default)]
    struct FakeEffects {
        taken: Option<&'static str>,
        applied: RefCell<Vec<(String, String)>>,
    }

    impl SettingsEffects for FakeEffects {
        fn apply(&self, old: &Settings, new: &Settings) -> CoreResult<()> {
            if self.taken == Some(new.shortcut.as_str()) {
                return Err(CoreError::Shortcut("It is taken.".into()));
            }
            let change = (old.shortcut.clone(), new.shortcut.clone());
            self.applied.borrow_mut().push(change);
            Ok(())
        }
    }

    fn service() -> (SettingsService, Mutex<MemoryStore>) {
        let store = Mutex::new(MemoryStore::default());
        (SettingsService::load(&store, true), store)
    }

    #[test]
    fn nothing_stored_means_defaults() {
        assert_eq!(service().0.snapshot(), Settings::default());
    }

    #[test]
    fn update_applies_stores_and_survives_a_reload() {
        let (s, store) = service();
        let effects = FakeEffects::default();
        let (old, new) = s.update(&store, &effects, |s| s.paused = true).unwrap();
        assert!(!old.paused && new.paused);
        assert!(s.snapshot().paused);
        assert!(SettingsService::load(&store, true).snapshot().paused);
    }

    #[test]
    fn unchanged_settings_do_nothing() {
        let (s, store) = service();
        let effects = FakeEffects::default();
        s.update(&store, &effects, |s| s.paused = false).unwrap();
        assert!(effects.applied.borrow().is_empty());
        assert_eq!(lock(&store).settings, None);
    }

    #[test]
    fn invalid_values_change_nothing() {
        let (s, store) = service();
        let effects = FakeEffects::default();
        assert!(s.update(&store, &effects, |s| s.max_items = 0).is_err());
        assert!(
            s.update(&store, &effects, |s| s.shortcut = "Shift+V".into())
                .is_err()
        );
        assert_eq!(s.snapshot(), Settings::default());
        assert!(effects.applied.borrow().is_empty());
        assert_eq!(lock(&store).settings, None);
    }

    #[test]
    fn rejected_shortcut_names_the_one_that_stays() {
        let (s, store) = service();
        let effects = FakeEffects {
            taken: Some("Cmd+Alt+KeyB"),
            ..FakeEffects::default()
        };
        let err = s
            .update(&store, &effects, |s| s.shortcut = "Cmd+Alt+KeyB".into())
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "It is taken. Your shortcut is still ⌘ ⇧ V."
        );
        assert_eq!(s.snapshot(), Settings::default());
    }

    #[test]
    fn failed_save_undoes_the_effects() {
        let (s, store) = service();
        lock(&store).save_fails = true;
        let effects = FakeEffects::default();
        let default = Settings::default().shortcut;
        let new = "Cmd+Alt+KeyB".to_string();
        assert!(
            s.update(&store, &effects, |s| s.shortcut = new.clone())
                .is_err()
        );
        assert_eq!(s.snapshot(), Settings::default());
        assert_eq!(
            *effects.applied.borrow(),
            [(default.clone(), new.clone()), (new, default)]
        );
    }

    #[test]
    fn corrupt_settings_start_paused_with_defaults() {
        let store = Mutex::new(MemoryStore::default());
        lock(&store).settings = Some("{broken".into());
        let s = SettingsService::load(&store, true).snapshot();
        assert_eq!(s, Settings::safe_fallback());
    }

    #[test]
    fn settings_that_fail_to_load_start_paused_with_defaults() {
        let store = Mutex::new(MemoryStore::default());
        lock(&store).load_fails = true;
        let s = SettingsService::load(&store, true);
        assert_eq!(s.snapshot(), Settings::safe_fallback());
        assert_eq!(s.for_retention(), None);
    }

    #[test]
    fn unknown_limits_trim_nothing_until_the_user_changes_one() {
        let store = Mutex::new(MemoryStore::default());
        lock(&store).settings = Some("{broken".into());
        let s = SettingsService::load(&store, true);
        let effects = FakeEffects::default();
        assert_eq!(s.for_retention(), None);

        s.update(&store, &effects, |s| s.paused = false).unwrap();
        assert_eq!(s.for_retention(), None, "not a limit");
        lock(&store).save_fails = true;
        assert!(s.update(&store, &effects, |s| s.max_items = 9).is_err());
        assert_eq!(s.for_retention(), None, "not saved");

        lock(&store).save_fails = false;
        s.update(&store, &effects, |s| s.max_items = 9).unwrap();
        assert_eq!(s.for_retention().map(|s| s.max_items), Some(9));
        // Readable settings are never held back.
        assert!(
            SettingsService::load(&store, true)
                .for_retention()
                .is_some()
        );
        assert!(service().0.for_retention().is_some());
    }
}
