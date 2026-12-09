use serde_json::json;
use wanderdelve_ground::Slab;

use super::mesh::SlabVertex;
use super::stairs::stairs_mesh;

fn flight(risers: serde_json::Value) -> Slab {
    let mut slab = json!({
        "at": [10, 5, 20], "turn": [0, -30, 0], "kind": "stairs", "steps": 4,
        "outline": [[0, 0], [3, 0], [3, 6], [0, 6]], "thickness": 0.5, "surface": "stone",
    });
    slab["risers"] = risers;
    Slab::read(slab).unwrap()
}

/// Each triangle's normal faces the way it's wound, counter-clockwise from outside.
fn wound_out(mesh: &[SlabVertex]) {
    for t in mesh.chunks(3) {
        let p = |i: usize| t[i].at.map(f64::from);
        let u = [0, 1, 2].map(|k| p(1)[k] - p(0)[k]);
        let w = [0, 1, 2].map(|k| p(2)[k] - p(0)[k]);
        let c = [
            u[1] * w[2] - u[2] * w[1],
            u[2] * w[0] - u[0] * w[2],
            u[0] * w[1] - u[1] * w[0],
        ];
        let n = t[0].normal.map(f64::from);
        assert!(c[0] * n[0] + c[1] * n[1] + c[2] * n[2] > 0.0, "{t:?}");
    }
}

#[test]
fn reads_a_flights_risers() {
    let absent = Slab::read(
        json!({"at": [0, 0, 0], "turn": [0, 0, 0], "outline": [[0, 0], [1, 0], [1, 1]], "thickness": 1}),
    )
    .unwrap();
    assert_eq!(
        (absent.kind.clone(), absent.steps, absent.risers.clone()),
        (None, 0, None)
    );
    assert_eq!(flight(json!(null)).risers, Some(json!(null)));
    assert_eq!(flight(json!("brick")).risers, Some(json!("brick")));
    assert_eq!(flight(json!("brick")).kind.as_deref(), Some("stairs"));
}

#[test]
fn a_closed_flight_has_treads_risers_and_an_underside() {
    let mut m = Vec::new();
    stairs_mesh(&flight(json!("brick")), (1, 2.0), Some((2, 4.0)), &mut m);
    wound_out(&m);
    let rise = 6.0 * 30f64.to_radians().sin();
    // Five treads, level, the last at the top of the flight.
    let treads: Vec<_> = m.iter().filter(|v| v.layer == 1 && v.normal[1] > 0.999).collect();
    assert_eq!(treads.len(), 5 * 6);
    let top = treads.iter().map(|v| f64::from(v.at[1])).fold(f64::MIN, f64::max);
    assert!((top - (5.0 + rise)).abs() < 1e-4, "{top}");
    // Four risers, upright, wearing their own picture.
    let risers: Vec<_> = m.iter().filter(|v| v.layer == 2).collect();
    assert_eq!(risers.len(), 4 * 6);
    assert!(
        risers
            .iter()
            .all(|v| v.normal[1].abs() < 1e-6 && v.normal[2] < -0.999)
    );
    // The underside faces down the slope.
    assert!(
        m.iter()
            .any(|v| v.layer == 1 && (f64::from(v.normal[1]) + 30f64.to_radians().cos()).abs() < 1e-5)
    );
}

#[test]
fn an_open_flight_is_boards_between_its_sides() {
    let mut m = Vec::new();
    stairs_mesh(&flight(json!(null)), (1, 2.0), None, &mut m);
    wound_out(&m);
    assert!(m.iter().all(|v| v.layer == 1));
    // Each board's top and underside.
    assert_eq!(m.iter().filter(|v| v.normal[1] > 0.999).count(), 5 * 6);
    assert_eq!(m.iter().filter(|v| v.normal[1] < -0.999).count(), 5 * 6);
}
