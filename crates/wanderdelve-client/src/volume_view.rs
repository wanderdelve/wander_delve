//! A volume's slider and its Mute box, as Options and play's menu show them.

/// Volume `level`'s slider, `width` wide and labelled by `label`, and its Mute box. Says whether
/// either changed.
pub fn volume(ui: &mut egui::Ui, label: egui::Id, level: &mut u8, muted: &mut bool, width: f32) -> bool {
    ui.style_mut().spacing.slider_width = width;
    let slid = ui
        .add_enabled(!*muted, egui::Slider::new(level, 0..=100).suffix("%"))
        .labelled_by(label)
        .changed();
    slid | ui.checkbox(muted, "Mute").changed()
}
