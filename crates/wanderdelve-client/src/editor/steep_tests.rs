use wanderdelve_edit::terrain::Terrain;
use wanderdelve_render::shapes::Geometry;
use wanderdelve_source::land::{Chunk, Ground};

use super::steep::overlay;

#[test]
fn the_overlay_covers_each_cell_too_steep_and_nothing_on_gentle_ground() {
    let mut ground = Ground::default();
    ground.insert(0, 0, Chunk::flat(40));
    let terrain = Terrain::new(ground);
    assert!(overlay(&terrain, 800.0, 800.0).is_none());
    terrain.edit(|g| {
        g.set_height(100, 100, 400);
        Vec::new()
    });
    let shape = overlay(&terrain, 800.0, 800.0).unwrap();
    let Geometry::Mesh(mesh) = &shape.geometry else {
        panic!("a mesh")
    };
    assert_eq!((mesh.corners.len(), mesh.triangles.len()), (16, 24), "four cells");
    let top = mesh.corners.iter().map(|c| c.place[1]).fold(0.0, f32::max);
    assert!(
        (top - 100.3).abs() < 1e-4,
        "laid just over the raised corner: {top}"
    );
    assert!(overlay(&terrain, 3000.0, 3000.0).is_none(), "out of reach");
    // Cell (99, 99) splits from its northwest corner to its southeast, the raised one, as the
    // ground's faces do; cell (100, 99) the other way.
    assert_eq!(&mesh.triangles[..6], &[0, 3, 1, 0, 2, 3]);
    assert_eq!(&mesh.triangles[6..12], &[4, 6, 5, 5, 6, 7]);
}
