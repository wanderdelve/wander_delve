use super::checked::{Checked, SETTLE_S};
use crate::loading::Loading;

/// Runs a frame at `time`, keeping up with `key`, and gives how many times work's been started.
fn frame(ctx: &egui::Context, time: f64, checked: &mut Checked<u32, u32>, key: u32, started: &mut u32) {
    let input = egui::RawInput {
        time: Some(time),
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| {
        checked.keep_up(ui.ctx(), key, || {
            *started += 1;
            Loading::done(Ok(key * 10))
        });
    });
    out.textures_delta.clear();
}

#[test]
fn it_works_at_once_then_again_only_when_a_change_settles() {
    let ctx = egui::Context::default();
    let (mut c, mut started) = (Checked::default(), 0);
    frame(&ctx, 0.0, &mut c, 1, &mut started);
    assert!(c.working() && c.have().is_none());
    frame(&ctx, 0.1, &mut c, 1, &mut started);
    assert_eq!((c.have(), started), (Some(&Ok(10)), 1));
    // It keeps changing, so it waits, showing what it had.
    for n in 2..6 {
        frame(&ctx, 0.1 * f64::from(n), &mut c, n, &mut started);
    }
    assert_eq!((c.have(), started), (Some(&Ok(10)), 1));
    assert!(!c.is_for(&5));
    let settled = 0.5 + SETTLE_S + 0.01;
    frame(&ctx, settled, &mut c, 5, &mut started);
    frame(&ctx, settled + 0.1, &mut c, 5, &mut started);
    assert_eq!((c.have(), started), (Some(&Ok(50)), 2));
    c.forget();
    assert!(c.have().is_none());
}
