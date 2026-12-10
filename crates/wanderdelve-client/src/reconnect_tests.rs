//! Getting back into the game when the connection drops.

use std::time::Duration;

use crate::reconnect::{AfterClose, after_close, delay};

#[test]
fn it_tries_at_once_then_less_and_less_often() {
    let waits: Vec<u64> = (0..8).map(|n| delay(n).as_secs()).collect();
    assert_eq!(waits, [0, 1, 2, 4, 8, 15, 15, 15]);
    assert_eq!(delay(0), Duration::ZERO);
}

#[test]
fn only_a_server_that_drops_you_without_saying_why_is_tried_again() {
    assert_eq!(after_close(true, false, None, "reset"), AfterClose::Retry);
    assert_eq!(
        after_close(true, false, Some("you entered the game somewhere else"), "closed"),
        AfterClose::End("You entered the game somewhere else.".into())
    );
    assert_eq!(after_close(true, true, None, "closed"), AfterClose::Leave);
    assert_eq!(
        after_close(false, false, None, "the world stopped"),
        AfterClose::End("the world stopped".into())
    );
}
