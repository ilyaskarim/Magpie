use crate::domain::error::CoreResult;
use crate::domain::organize::NamedList;

/// Named lists, and renaming and editing items. Names and texts are checked
/// by the caller (see [`crate::domain::organize`]).
pub trait Organizer {
    /// All lists, oldest first.
    fn lists(&self) -> CoreResult<Vec<NamedList>>;
    fn create_list(&mut self, list: &NamedList) -> CoreResult<()>;
    fn rename_list(&mut self, id: &str, name: &str) -> CoreResult<()>;
    /// Its items stay in the history.
    fn delete_list(&mut self, id: &str) -> CoreResult<()>;

    /// The ids of the lists that have all of `items`.
    fn lists_with(&self, items: &[String]) -> CoreResult<Vec<String>>;

    /// Puts items in a list, which ends their time limit, or takes them out.
    fn set_in_list(&mut self, list: &str, items: &[String], included: bool) -> CoreResult<()>;

    /// Gives an item a name, or removes it.
    fn rename_item(&mut self, id: &str, name: Option<&str>) -> CoreResult<()>;

    /// Replaces the text of a text item, and its name. Formatting goes, a time
    /// limit stays.
    fn edit_item(&mut self, id: &str, name: Option<&str>, text: &str) -> CoreResult<()>;

    /// Adds a text item `new_id` that comes from the same app as `id` and has
    /// the same time limit.
    fn add_edited(
        &mut self,
        id: &str,
        new_id: &str,
        name: Option<&str>,
        text: &str,
        at: i64,
    ) -> CoreResult<()>;
}
