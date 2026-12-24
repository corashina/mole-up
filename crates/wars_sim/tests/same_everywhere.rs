//! Falling pieces must take the same way on every computer, or a test passes here and fails there.
//! GitHub runs this on Linux, and on Windows on the way into main.

use rapier3d::prelude::*;

/// Takes the bits of a number into a sum that any difference changes.
fn mix(sum: u32, number: f32) -> u32 {
    (sum ^ number.to_bits())
        .wrapping_mul(0x0100_0193)
        .rotate_left(5)
}

#[test]
fn a_group_of_pieces_falls_the_same_way_on_every_computer() {
    let mut world = PhysicsWorld::new();
    world
        .colliders
        .insert(ColliderBuilder::cuboid(20.0, 0.5, 20.0));
    let mut sum = 0x811c_9dc5;
    for k in 0..60 {
        let k = k as f32;
        // Pieces that do not lie along one axis, so the library must find the axes of the group.
        let body = RigidBodyBuilder::dynamic()
            .translation(Vector::new(k * 0.2 - 6.0, 2.0 + k * 0.4, k % 7.0))
            .angvel(Vector::new(0.3, k * 0.02, 0.2));
        let body = world.bodies.insert(body);
        for (at, half) in [
            (Vector::ZERO, Vector::new(0.9, 0.1, 0.5)),
            (Vector::new(0.7, 0.6, 0.013 * k), Vector::new(0.1, 0.5, 0.4)),
            (Vector::new(-0.5, 0.4, 0.3), Vector::new(0.3, 0.3, 0.1)),
        ] {
            let piece = ColliderBuilder::cuboid(half.x, half.y, half.z).translation(at);
            let bodies = &mut world.bodies;
            world.colliders.insert_with_parent(piece, body, bodies);
        }
    }
    for _ in 0..180 {
        world.step();
    }
    for (_, body) in world.bodies.iter() {
        let pose = body.position();
        let numbers = pose.translation.to_array().into_iter();
        for number in numbers.chain(pose.rotation.to_array()) {
            sum = mix(sum, number);
        }
    }
    // Only a new version of the physics library may change this number. If nobody touched that,
    // look at the comment above rapier3d in Cargo.toml.
    assert_eq!(sum, 0x67e8_1b04, "{sum:#010x}");
}
