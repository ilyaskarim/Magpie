//! Which copies must never be read or stored (AD-6). Decided from the list of
//! formats, marker values and the source app, before any content is read.

/// Present on the clipboard: never record this copy.
const CONCEALED: &[&str] = &[
    "org.nspasteboard.ConcealedType",
    "org.nspasteboard.TransientType",
    "ExcludeClipboardContentFromMonitorProcessing",
    "Clipboard Viewer Ignore",
];

/// A Windows marker whose value decides: 0 means "keep out of history".
pub const CAN_INCLUDE_IN_HISTORY: &str = "CanIncludeInClipboardHistory";

/// The values of marker formats that carry one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Markers {
    /// [`CAN_INCLUDE_IN_HISTORY`], or `None` if it is absent or unreadable.
    pub can_include_in_history: Option<u32>,
}

pub fn should_capture(
    formats: &[String],
    markers: Markers,
    source_app: Option<&str>,
    paused: bool,
    ignored_apps: &[String],
) -> bool {
    if paused {
        return false;
    }
    if formats.iter().any(|f| CONCEALED.contains(&f.as_str())) {
        return false;
    }
    // Present but unreadable counts as 0: when in doubt, keep it out.
    if formats.iter().any(|f| f == CAN_INCLUDE_IN_HISTORY)
        && markers.can_include_in_history.unwrap_or(0) == 0
    {
        return false;
    }
    !source_app.is_some_and(|app| is_ignored(app, ignored_apps))
}

fn is_ignored(app: &str, ignored_apps: &[String]) -> bool {
    let app = app.trim().to_lowercase();
    ignored_apps.iter().any(|i| i.trim().to_lowercase() == app)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn formats(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| (*n).to_string()).collect()
    }

    fn allowed(names: &[&str], value: Option<u32>) -> bool {
        let markers = Markers {
            can_include_in_history: value,
        };
        should_capture(&formats(names), markers, Some("Notes"), false, &[])
    }

    #[test]
    fn ordinary_copies_are_captured() {
        assert!(allowed(&["public.utf8-plain-text"], None));
    }

    #[test]
    fn concealed_and_transient_copies_are_not() {
        for marker in CONCEALED {
            assert!(!allowed(&["public.utf8-plain-text", marker], None));
        }
        assert!(!allowed(&[CAN_INCLUDE_IN_HISTORY], Some(0)));
        assert!(!allowed(&[CAN_INCLUDE_IN_HISTORY], None));
        assert!(allowed(&[CAN_INCLUDE_IN_HISTORY], Some(1)));
    }

    #[test]
    fn paused_captures_nothing() {
        let f = formats(&["public.utf8-plain-text"]);
        assert!(!should_capture(&f, Markers::default(), None, true, &[]));
    }

    #[test]
    fn ignored_apps_match_whatever_the_case() {
        let ignored = formats(&["KeePassXC", " Élan "]);
        let f = formats(&["public.utf8-plain-text"]);
        let ok = |app| should_capture(&f, Markers::default(), app, false, &ignored);
        assert!(!ok(Some("keepassxc")));
        assert!(!ok(Some("ÉLAN")));
        assert!(ok(Some("KeePass")));
        assert!(ok(None));
    }
}
