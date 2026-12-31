use serde_json::json;

use super::look::Look;

#[test]
fn a_piece_in_a_style_bodies_dont_build_is_picked_as_a_fine_one() {
    use super::assemble::picks;
    let worn = |style: &str| {
        Look::from_value(
            &json!({"body": "humanoid", "armor": {"chest": {"type": "cloth", "style": style, "colors": ["#808080", "#404040"]}}}),
        )
    };
    assert!(picks(&worn("plain"), "armor:chest", "cloth"));
    assert!(picks(&worn("fine"), "armor:chest", "cloth"));
    assert!(picks(&worn("tattered"), "armor:chest", "cloth-tattered"));
    assert!(!picks(&worn("tattered"), "armor:chest", "cloth"));
}
