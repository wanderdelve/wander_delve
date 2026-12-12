use super::snap::{REACH_FT, SIZES, SnapGrid, size_name};

#[test]
fn it_snaps_only_when_its_on_to_the_size_chosen() {
    let mut grid = SnapGrid::default();
    assert_eq!(grid.snap([3.3, -4.9]), [3.3, -4.9]);
    grid.on = true;
    assert_eq!(grid.snap([3.3, -4.9]), [4.0, -4.0]);
    grid.size = 0.5;
    assert_eq!(grid.snap([3.3, -4.9]), [3.5, -5.0]);
    let names: Vec<String> = SIZES.iter().map(|&s| size_name(s)).collect();
    assert_eq!(names, ["6 in", "1 ft", "2 ft", "4 ft"]);
}

#[test]
fn its_lines_reach_round_the_pointer_every_fourth_brighter() {
    let grid = SnapGrid { on: true, size: 4.0 };
    let lines = grid.lines([10.0, 10.0]);
    assert_eq!(lines.len(), 2 * 9, "4 each side of the middle line, each way");
    let (bright, points) = &lines[5];
    assert!(*bright, "the line at x 16 is the fourth");
    assert_eq!(points.first(), Some(&[16.0, 12.0 - REACH_FT]));
    assert_eq!(points.len(), 33, "a point a foot along 32 ft");
    assert_eq!(lines.iter().filter(|l| l.0).count(), 4);
    let fine = SnapGrid { on: true, size: 0.5 }.lines([0.0, 0.0]);
    assert_eq!(fine.len(), 2 * 65);
    assert_eq!(fine[0].1.len(), 65, "a point a line apart");
}
