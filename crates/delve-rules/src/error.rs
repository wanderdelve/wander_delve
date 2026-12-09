use std::fmt;
use std::sync::Arc;

/// Something the rules couldn't read or allow: a file that's missing a part or broken, or a choice
/// they don't take. Cheap to clone, so what's kept can be handed to everyone who asks.
#[derive(Debug, Clone, PartialEq)]
pub struct Error(Arc<str>);

impl Error {
    pub fn new(message: impl Into<String>) -> Error {
        Error(message.into().into())
    }

    /// The same error, with where it was found in front.
    pub fn context(self, at: impl fmt::Display) -> Error {
        Error::new(format!("{at}: {}", self.0))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

/// Returns early with an error made like format!.
#[macro_export]
macro_rules! bail {
    ($($arg:tt)*) => {
        return Err($crate::Error::new(format!($($arg)*)))
    };
}
