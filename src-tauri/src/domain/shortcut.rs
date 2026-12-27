//! Checking and naming keyboard shortcuts such as `CmdOrCtrl+Shift+V`. The
//! OS adapter has the final say on whether a key exists and is free.

use super::error::{CoreError, CoreResult};

/// Cmd+Shift+V on macOS, Ctrl+Shift+V on Windows.
pub const DEFAULT_SHORTCUT: &str = "CmdOrCtrl+Shift+V";
pub const DEFAULT_STACK_SHORTCUT: &str = "CmdOrCtrl+Shift+C";

#[derive(Debug, Default, PartialEq, Eq)]
struct Parts {
    ctrl: bool,
    alt: bool,
    /// Cmd on macOS, the Windows key elsewhere.
    cmd: bool,
    shift: bool,
    key: String,
}

fn split(shortcut: &str, mac: bool) -> Parts {
    let mut parts = Parts::default();
    for token in shortcut.split('+').map(str::trim) {
        match token.to_lowercase().as_str() {
            "ctrl" | "control" => parts.ctrl = true,
            "alt" | "option" => parts.alt = true,
            "cmd" | "command" | "super" => parts.cmd = true,
            "shift" => parts.shift = true,
            "cmdorctrl" | "cmdorcontrol" | "commandorctrl" | "commandorcontrol" => {
                if mac {
                    parts.cmd = true;
                } else {
                    parts.ctrl = true;
                }
            }
            _ => parts.key = key_name(token),
        }
    }
    parts
}

/// `KeyV` → `V`, `Digit1` → `1`, `ArrowUp` → `↑`.
fn key_name(token: &str) -> String {
    let named = match token {
        "ArrowUp" => "↑",
        "ArrowDown" => "↓",
        "ArrowLeft" => "←",
        "ArrowRight" => "→",
        "Comma" => ",",
        "Period" => ".",
        "Slash" => "/",
        "Backslash" => "\\",
        "Semicolon" => ";",
        "Quote" => "'",
        "BracketLeft" => "[",
        "BracketRight" => "]",
        "Minus" => "-",
        "Equal" => "=",
        "Backquote" => "`",
        _ => "",
    };
    if !named.is_empty() {
        return named.into();
    }
    let short = ["Key", "Digit"]
        .iter()
        .find_map(|p| token.strip_prefix(p))
        .filter(|rest| rest.chars().count() == 1)
        .unwrap_or(token);
    if short.chars().count() == 1 {
        short.to_uppercase()
    } else {
        short.into()
    }
}

/// Rejects shortcuts without Cmd, Ctrl or Alt, and the everyday editing ones
/// that a global shortcut would take away from every app.
pub fn validate(shortcut: &str, mac: bool) -> CoreResult<()> {
    let p = split(shortcut, mac);
    if p.key.is_empty() {
        return Err(CoreError::Shortcut("That shortcut has no key.".into()));
    }
    if !(p.ctrl || p.alt || p.cmd) {
        let add = if mac {
            "⌘, ⌥ or ⌃"
        } else {
            "Ctrl or Alt"
        };
        return Err(CoreError::Shortcut(format!(
            "Add {add} so the shortcut does not block normal typing."
        )));
    }
    let only_primary = !p.alt && !p.shift && p.cmd == mac && p.ctrl != mac;
    let used_for = match p.key.as_str() {
        "C" => "Copy",
        "V" => "Paste",
        "X" => "Cut",
        "Z" => "Undo",
        "A" => "Select All",
        _ => "",
    };
    if only_primary && !used_for.is_empty() {
        return Err(CoreError::Shortcut(format!(
            "{} is already used for {used_for}.",
            label(shortcut, mac)
        )));
    }
    Ok(())
}

/// How settings show it: `⌘ ⇧ V` on macOS, `Ctrl+Shift+V` elsewhere.
pub fn label(shortcut: &str, mac: bool) -> String {
    let p = split(shortcut, mac);
    if !mac {
        return windows_label(&p);
    }
    let mods = [(p.ctrl, "⌃"), (p.alt, "⌥"), (p.cmd, "⌘"), (p.shift, "⇧")];
    join(&mods, &p.key, " ")
}

/// How menus show it: `⇧⌘V` on macOS, `Ctrl+Shift+V` elsewhere.
pub fn menu_label(shortcut: &str, mac: bool) -> String {
    let p = split(shortcut, mac);
    if !mac {
        return windows_label(&p);
    }
    let mods = [(p.ctrl, "⌃"), (p.alt, "⌥"), (p.shift, "⇧"), (p.cmd, "⌘")];
    join(&mods, &p.key, "")
}

fn windows_label(p: &Parts) -> String {
    let mods = [
        (p.cmd, "Win"),
        (p.ctrl, "Ctrl"),
        (p.alt, "Alt"),
        (p.shift, "Shift"),
    ];
    join(&mods, &p.key, "+")
}

fn join(mods: &[(bool, &str)], key: &str, separator: &str) -> String {
    let mut names: Vec<&str> = mods.iter().filter(|(on, _)| *on).map(|(_, n)| *n).collect();
    names.push(key);
    names.join(separator)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_valid_and_named_per_platform() {
        for mac in [true, false] {
            validate(DEFAULT_SHORTCUT, mac).unwrap();
        }
        assert_eq!(label(DEFAULT_SHORTCUT, true), "⌘ ⇧ V");
        assert_eq!(menu_label(DEFAULT_SHORTCUT, true), "⇧⌘V");
        assert_eq!(label(DEFAULT_SHORTCUT, false), "Ctrl+Shift+V");
        assert_eq!(menu_label(DEFAULT_SHORTCUT, false), "Ctrl+Shift+V");
        assert_eq!(label("Ctrl+Alt+Cmd+Shift+Digit1", true), "⌃ ⌥ ⌘ ⇧ 1");
        assert_eq!(label("Alt+ArrowUp", false), "Alt+↑");
        assert_eq!(label("Alt+F5", true), "⌥ F5");
    }

    #[test]
    fn needs_a_real_modifier() {
        for s in ["V", "Shift+V", "F5"] {
            let err = validate(s, true).unwrap_err();
            assert!(matches!(err, CoreError::Shortcut(_)), "{err:?}");
            assert_eq!(
                err.to_string(),
                "Add ⌘, ⌥ or ⌃ so the shortcut does not block normal typing."
            );
        }
        let err = validate("Shift+V", false).unwrap_err().to_string();
        assert!(err.contains("Ctrl or Alt"), "{err}");
        assert!(validate("Cmd+Shift", true).is_err());
        assert!(validate("", true).is_err());
    }

    #[test]
    fn everyday_editing_shortcuts_are_refused() {
        let err = validate("Cmd+KeyC", true).unwrap_err().to_string();
        assert_eq!(err, "⌘ C is already used for Copy.");
        let err = validate("Ctrl+V", false).unwrap_err().to_string();
        assert_eq!(err, "Ctrl+V is already used for Paste.");
        validate("Ctrl+V", true).unwrap();
        validate("Cmd+Alt+C", true).unwrap();
    }
}
