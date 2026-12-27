//! What a list of items is narrowed down to, besides the search text.

use super::flavor::Flavor;

/// The types the user can choose from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TypeFilter {
    /// Plain and formatted text that is no link or colour.
    Text,
    Link,
    Color,
    Image,
    File,
}

impl TypeFilter {
    pub fn flavor(self) -> Option<Flavor> {
        match self {
            TypeFilter::Link => Some(Flavor::Link),
            TypeFilter::Color => Some(Flavor::Color),
            _ => None,
        }
    }
}

/// Every condition must hold; `None` and `false` allow everything.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Filter {
    pub pinned_only: bool,
    /// The id of a named list.
    pub list: Option<String>,
    #[serde(rename = "type")]
    pub kind: Option<TypeFilter>,
    /// The exact name of the app it was copied from.
    pub app: Option<String>,
    /// Last copied at or after this time, in Unix milliseconds.
    pub since: Option<i64>,
}
