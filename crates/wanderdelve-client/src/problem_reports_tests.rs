use std::sync::{Arc, Mutex};

use base64::Engine;
use wanderdelve_protocol::create::ProblemReport;

use crate::problem_reports::{Filer, Reports};
use crate::testing::fresh;

/// What a filer was given, and a filer that keeps it and answers `answer`.
fn keeping(answer: Result<i64, String>) -> (Arc<Mutex<Option<ProblemReport>>>, Filer) {
    let got = Arc::new(Mutex::new(None));
    let kept = got.clone();
    (
        got,
        Box::new(move |r| {
            *kept.lock().unwrap() = Some(r);
            answer
        }),
    )
}

/// Polls till a line comes for the log.
fn polled(
    reports: &mut Reports,
    shared: &mut crate::Shared,
    mut filer: Option<Filer>,
) -> (String, &'static str) {
    let ctx = egui::Context::default();
    for _ in 0..500 {
        let line = reports.poll(&ctx, shared, || filer.take().ok_or("asked twice".to_string()));
        if let Some(line) = line {
            return line;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("no line came");
}

#[test]
fn a_report_waits_for_the_screenshot_and_goes_with_it_as_a_jpeg() {
    let (_dir, mut shared) = fresh();
    let mut reports = Reports::default();
    reports.file(
        &mut shared,
        ProblemReport {
            note: "stuck".into(),
            ..Default::default()
        },
    );
    assert!(shared.screenshot_wanted && reports.busy());
    // The window draws the world and reads it back.
    shared.screenshot = Some(image::RgbaImage::from_pixel(64, 32, image::Rgba([1, 2, 3, 255])));
    let (got, filer) = keeping(Ok(7));
    let line = polled(&mut reports, &mut shared, Some(filer));
    assert_eq!(line, ("Your report's sent. Thank you!".into(), "status"));
    assert!(!reports.busy() && !shared.screenshot_wanted && shared.screenshot.is_none());
    let sent = got.lock().unwrap().take().unwrap();
    assert_eq!(sent.note, "stuck");
    let jpeg = base64::engine::general_purpose::STANDARD
        .decode(sent.screenshot)
        .unwrap();
    assert_eq!(image::load_from_memory(&jpeg).unwrap().width(), 64);
}

#[test]
fn with_no_screenshot_a_report_goes_without_and_a_refusal_is_said() {
    let (_dir, mut shared) = fresh();
    let mut reports = Reports::default();
    reports.file(&mut shared, ProblemReport::default());
    let (got, filer) = keeping(Err("too many".into()));
    let line = polled(&mut reports, &mut shared, Some(filer));
    assert_eq!(line, ("Your report wasn't sent: too many".into(), "error"));
    assert_eq!(got.lock().unwrap().take().unwrap().screenshot, "");
    assert!(!shared.screenshot_wanted);

    // With nowhere to send it, it says so.
    reports.file(&mut shared, ProblemReport::default());
    let line = polled(&mut reports, &mut shared, None);
    assert_eq!(line, ("Your report wasn't sent: asked twice".into(), "error"));
}
