//! Named lists, and renaming and editing items.

use super::error::{CoreError, CoreResult};
use super::item::is_blank;

pub const MAX_NAME_CHARS: usize = 60;

/// A list the user made. Its items are kept, like pinned ones.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct NamedList {
    pub id: String,
    pub name: String,
}

/// A trimmed name of a list; the error is a sentence for the user.
pub fn list_name(name: &str) -> CoreResult<String> {
    checked_name(name)?.ok_or_else(|| CoreError::Rejected("Enter a name for the list.".into()))
}

/// A trimmed name of an item; `None` if it is empty, which removes the name.
pub fn checked_name(name: &str) -> CoreResult<Option<String>> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(CoreError::Rejected(format!(
            "Enter a name of at most {MAX_NAME_CHARS} characters."
        )));
    }
    Ok((!name.is_empty()).then_some(name))
}

/// Text that replaces an item's own.
pub fn checked_text(text: &str) -> CoreResult<&str> {
    if is_blank(text) {
        return Err(CoreError::Rejected("The text cannot be empty.".into()));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_trimmed_and_limited() {
        assert_eq!(list_name("  My \n list ").unwrap(), "My list");
        assert!(list_name("  ").is_err());
        assert_eq!(checked_name(" ").unwrap(), None);
        assert!(checked_name(&"é".repeat(MAX_NAME_CHARS)).is_ok());
        assert!(checked_name(&"é".repeat(MAX_NAME_CHARS + 1)).is_err());
    }
}
