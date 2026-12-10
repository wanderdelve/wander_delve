use std::fmt;
use std::sync::Arc;

/// Something the ground couldn't read: a file that's missing a part, or broken. Cheap to clone, so
/// what's kept can be handed to everyone who asks.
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

impl From<wanderdelve_world::files::FilesError> for Error {
    fn from(e: wanderdelve_world::files::FilesError) -> Error {
        Error::new(e.to_string())
    }
}

impl From<wanderdelve_source::Error> for Error {
    fn from(e: wanderdelve_source::Error) -> Error {
        Error::new(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// Returns early with an error made like format!.
#[macro_export]
macro_rules! bail {
    ($($arg:tt)*) => {
        return Err($crate::Error::new(format!($($arg)*)))
    };
}
