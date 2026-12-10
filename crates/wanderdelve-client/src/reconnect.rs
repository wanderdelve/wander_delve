//! Getting back into the game when a server's connection drops, as when the network blinks:
//! play enters again as it did the first time, and the server says everything over. It tries at
//! once, then less and less often, till it's in or you go back. A server that says why it let you
//! go, as when you've entered somewhere else, gets a Try again button instead, so two copies of
//! the app don't take turns throwing each other out. Logging off, and playing alone, end play.

use std::time::Duration;

/// How long to wait before each try after the first, in seconds; the last repeats.
pub const RETRY_S: [u64; 5] = [1, 2, 4, 8, 15];
/// An error from the server this soon before its connection ends says why it ended.
pub const TOLD_WITHIN: Duration = Duration::from_secs(1);

/// How long to wait before try `tries`, counted from 0.
pub fn delay(tries: u32) -> Duration {
    match tries {
        0 => Duration::ZERO,
        n => Duration::from_secs(RETRY_S[(n as usize - 1).min(RETRY_S.len() - 1)]),
    }
}

/// What play does as its connection ends.
#[derive(Debug, PartialEq, Eq)]
pub enum AfterClose {
    /// Leaves, as you logged off.
    Leave,
    /// Ends, saying why.
    End(String),
    /// Enters again.
    Retry,
}

/// What play does as its connection ends with `why`: `on_server` unless alone, `leaving` once
/// you've logged off, and `told` what the server said just before, if it said why.
pub fn after_close(on_server: bool, leaving: bool, told: Option<&str>, why: &str) -> AfterClose {
    if leaving {
        AfterClose::Leave
    } else if !on_server {
        AfterClose::End(why.into())
    } else if let Some(told) = told {
        let mut said = told.trim_end_matches('.').to_string();
        if let Some(first) = said.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        AfterClose::End(format!("{said}."))
    } else {
        AfterClose::Retry
    }
}
