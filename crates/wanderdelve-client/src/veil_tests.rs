use std::time::{Duration, Instant};

use super::{MOST, Veil};

#[test]
fn it_hides_the_world_till_the_window_says_it_s_ready() {
    let now = Instant::now();
    let mut veil = Veil::new(now);
    // Left from before you arrived.
    let mut ready = Some(true);
    assert!(veil.hides(&mut ready, now));
    assert_eq!(ready, None, "it's asked again");
    let mut ready = Some(false);
    assert!(veil.hides(&mut ready, now + Duration::from_secs(1)));
    let mut ready = Some(true);
    assert!(!veil.hides(&mut ready, now + Duration::from_secs(2)));
    let mut ready = Some(false);
    assert!(
        !veil.hides(&mut ready, now + Duration::from_secs(3)),
        "once lifted, it stays up"
    );
}

#[test]
fn it_waits_no_longer_than_its_most_nor_for_no_window() {
    let now = Instant::now();
    let mut veil = Veil::new(now);
    let mut ready = None;
    veil.hides(&mut ready, now);
    let mut ready = Some(false);
    assert!(!veil.hides(&mut ready, now + MOST), "it's waited long enough");

    let mut veil = Veil::new(now);
    let mut ready = None;
    veil.hides(&mut ready, now);
    assert!(
        !veil.hides(&mut ready, now),
        "no window says, so there's none to wait for"
    );
}
