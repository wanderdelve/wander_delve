use serde_json::{Value, json};

use crate::road_cells::RoadCells;

fn rec(v: Value) -> (String, Value) {
    (v["id"].as_str().unwrap_or("x").to_string(), v)
}

#[test]
fn roads_and_worn_areas_mark_the_cells_they_cover() {
    let road = json!({"id": "road0001", "kind": "road", "points": [[0, 100, 14], [512, 100, 14]], "seed": 3});
    let path = json!({"id": "road0002", "kind": "footpath", "points": [[100, 0, 3], [100, 512, 3]]});
    let trail = json!({"id": "road0004", "kind": "trail", "points": [[0, 400, 6], [512, 400, 6]]});
    let odd = json!({"id": "road0005", "kind": "highway", "points": [[0, 200, 6], [512, 200, 6]]});
    let worn = json!({"id": "worn0001", "surface": "cobbles", "outline": [[200, 200], [260, 200], [260, 260], [200, 260]]});
    let over = json!({"id": "worn0002", "surface": "earth", "outline": [[300, 96], [324, 96], [324, 120]]});
    let bad = json!({"id": "worn0003", "surface": "lava", "outline": [[0, 0], [1, 0], [1, 1]]});
    let cells = RoadCells::read(
        [road, path, trail, odd, json!({"id": "road0006"})]
            .into_iter()
            .map(rec)
            .collect(),
        [worn, over, bad].into_iter().map(rec).collect(),
    );
    assert_eq!((cells.tracks.len(), cells.worn.len()), (3, 2));
    assert!(!cells.is_empty());
    let t = cells.tile(0, 0).unwrap();
    let at = |x: f64, z: f64| t[(z / 8.0) as usize * 64 + (x / 8.0) as usize];
    assert_eq!(at(400.0, 100.0), 3, "the road");
    assert_eq!(at(400.0, 92.0), 3, "half its width out");
    assert_eq!(at(400.0, 120.0), 0);
    assert_eq!(at(100.0, 460.0), 1, "the footpath, a cell wide");
    assert_eq!(at(100.0, 100.0), 3, "the road over the footpath where they cross");
    assert_eq!(at(108.0, 100.0), 3);
    assert_eq!(at(230.0, 230.0), 6, "cobbles");
    assert_eq!(at(318.0, 98.0), 4, "a worn area over a road");
    assert_eq!(at(400.0, 400.0), 2, "a trail paints as it's drawn");
    assert_eq!(cells.tile(5, 5), None);
    assert!(RoadCells::read(Vec::new(), Vec::new()).is_empty());
}

#[test]
fn a_road_with_one_point_or_a_bend_still_marks_its_cells() {
    let bend = json!({"id": "road0001", "kind": "trail", "points": [[0, 0, 6], [200, 0, 6], [200, 200, 6]], "seed": 7});
    let dot = json!({"id": "road0002", "kind": "footpath", "points": [[300, 300, 3]]});
    let cells = RoadCells::read(vec![rec(bend), rec(dot)], Vec::new());
    let t = cells.tile(0, 0).unwrap();
    let at = |x: f64, z: f64| t[(z / 8.0) as usize * 64 + (x / 8.0) as usize];
    assert_eq!(at(100.0, 4.0), 2);
    assert_eq!(at(204.0, 100.0), 2);
    assert_eq!(at(300.0, 300.0), 1);
}
