use wars_levels::{Campaign, Owner, Plot, campaign, problems};

fn load() -> Campaign {
    campaign().expect("the built-in data loads")
}

#[test]
fn every_house_is_sound() {
    assert_eq!(problems(&load()), Vec::<String>::new());
}

#[test]
fn both_houses_are_equal_and_face_each_other_across_the_fence() {
    let Campaign { rules, houses, .. } = load();
    for house in &houses {
        let plot = Plot::new([house, house], &rules);
        let [yours, theirs] = Owner::BOTH.map(|owner| plot.parts(owner, house, &rules));
        for (a, b) in yours.iter().zip(&theirs) {
            for axis in [0, 2] {
                assert!((a.min[axis] + b.max[axis]).abs() < 1e-3, "{}", a.id);
            }
            assert_eq!((a.min[1], a.max[1], &a.id), (b.min[1], b.max[1], &b.id));
        }
        // Footings and posts may stand out a little.
        let front = yours.iter().map(|p| p.min[2]).fold(f32::MAX, f32::min);
        assert!((front - plot.garden).abs() < 0.2, "{}: {front}", house.id);
        for part in &yours {
            assert!(part.max[0] < plot.half[0] - 3.0, "{}", part.id);
            assert!(part.max[2] < plot.half[1] - 3.0, "{}", part.id);
        }
    }
}
