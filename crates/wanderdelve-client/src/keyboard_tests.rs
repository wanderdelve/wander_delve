use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

/// A window low on a short screen with a field of `rows` lines in it, and where the keyboard's
/// top is, in pixels, if it's up.
struct Shown {
    rows: usize,
    text: String,
    top: Option<f32>,
}

fn harness(rows: usize) -> Harness<'static, Shown> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(800.0, 400.0))
        .build_ui_state(
            |ui, shown: &mut Shown| {
                crate::theme::install(ui.ctx());
                egui::Window::new("Report a problem")
                    .fixed_pos(egui::pos2(100.0, 300.0 - shown.rows as f32 * 14.0))
                    .show(ui.ctx(), |ui| {
                        let label = ui.label("What went wrong");
                        ui.add(egui::TextEdit::multiline(&mut shown.text).desired_rows(shown.rows))
                            .labelled_by(label.id);
                    });
                super::clear(ui.ctx(), shown.top);
            },
            Shown {
                rows,
                text: String::new(),
                top: None,
            },
        );
    h.run();
    h.get_by_role(Role::MultilineTextInput).focus();
    h.run_steps(3);
    h
}

/// Where the field being typed in is, and where it shows.
fn field(h: &Harness<'_, Shown>) -> (egui::Rect, egui::Rect) {
    let id = h.ctx.memory(|m| m.focused()).expect("it's being typed in");
    let field = h.ctx.read_response(id).unwrap();
    let moved = h
        .ctx
        .layer_transform_to_global(field.layer_id)
        .unwrap_or_default();
    (field.rect, moved * field.rect)
}

#[test]
fn a_window_s_field_slides_over_the_keyboard_and_back() {
    let mut h = harness(2);
    let (at, seen) = field(&h);
    assert_eq!(at, seen, "with no keyboard nothing moves");
    let top = 150.0;
    assert!(at.bottom() > top, "it's where the keyboard goes");
    h.state_mut().top = Some(top * h.ctx.pixels_per_point());
    h.run_steps(3);
    let (_, seen) = field(&h);
    assert!(seen.top() >= 0.0 && seen.bottom() <= top, "it's at {seen:?}");

    h.state_mut().top = None;
    h.run_steps(3);
    let (at, seen) = field(&h);
    assert_eq!(at, seen, "it's back");
}

#[test]
fn a_field_too_tall_for_what_the_keyboard_leaves_shows_its_last_lines() {
    let mut h = harness(12);
    let top = 100.0;
    h.state_mut().top = Some(top * h.ctx.pixels_per_point());
    h.run_steps(3);
    let (at, seen) = field(&h);
    assert!(at.height() > top, "it's taller than what's left");
    assert!(
        seen.bottom() <= top && seen.bottom() > top - 20.0,
        "it's at {seen:?}"
    );
}
