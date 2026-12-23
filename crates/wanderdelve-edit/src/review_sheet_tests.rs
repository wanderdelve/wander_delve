use super::*;

#[test]
fn a_page_has_a_row_an_object_its_cells_fitted_and_its_empty_ones_grey() {
    let red = RgbaImage::from_pixel(40, 20, Rgba([255, 0, 0, 255]));
    let rows = [
        Row {
            name: "crate".into(),
            cells: [None, Some(red.clone()), Some(red.clone()), Some(red)],
        },
        Row {
            name: "barrel".into(),
            cells: [None, None, None, None],
        },
    ];
    let p = page(&rows, (80, 60));
    assert_eq!(p.dimensions(), (4 * 80 + 3 * 4, 22 + 2 * (22 + 60 + 4)));
    let top = 22 + 22;
    // The before column's picture fills its width, centred down: grey above and below it.
    assert_eq!(p.get_pixel(84 + 40, top + 30).0, [255, 0, 0, 255]);
    assert_eq!(p.get_pixel(84 + 40, top + 2).0, EMPTY.0);
    assert_eq!(p.get_pixel(40, top + 30).0, EMPTY.0);
    // Each row's name is written over it.
    let label = (0..200).flat_map(|x| (22..44).map(move |y| (x, y)));
    assert!(label.into_iter().any(|(x, y)| p.get_pixel(x, y).0[0] > 150));
}

#[test]
fn names_sort_by_their_trailing_numbers() {
    let mut names = vec!["hay 10", "hay 2", "cart", "Hay 1"];
    names.sort_by_key(|n| natural(n));
    assert_eq!(names, ["cart", "Hay 1", "hay 2", "hay 10"]);
}

#[test]
fn a_reference_is_found_by_its_objects_id() {
    let dir = tempfile::tempdir().unwrap();
    image::RgbImage::new(2, 2)
        .save(dir.path().join("b1.jpg"))
        .unwrap();
    assert_eq!(reference(dir.path(), "b1"), Some(dir.path().join("b1.jpg")));
    assert_eq!(reference(dir.path(), "b2"), None);
}
