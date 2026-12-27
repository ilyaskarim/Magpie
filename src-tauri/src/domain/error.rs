/// The error type of everything below the shell (AD-14). It never carries
/// clipboard contents, only what went wrong and where.
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("History database error: {0}")]
    Storage(String),
    #[error("Clipboard error: {0}")]
    Clipboard(String),
    #[error("This item is no longer in history")]
    NotFound,
    #[error("Paste-back error: {0}")]
    Paste(String),
    #[error("Sound error: {0}")]
    Sound(String),
    /// A rejected settings change. Already a full sentence for the user.
    #[error("{0}")]
    Settings(String),
    /// A name or text that cannot be used. Already a full sentence.
    #[error("{0}")]
    Rejected(String),
    /// A shortcut that cannot be used. Already a full sentence for the user;
    /// `SettingsService` adds which shortcut stays in force.
    #[error("{0}")]
    Shortcut(String),
}

pub type CoreResult<T> = Result<T, CoreError>;
