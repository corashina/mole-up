use mole_prototype::sim::*;
use rapier3d::math::Vector;
use std::time::Instant;

fn run(s: &mut Sim, secs: f32, label: &str) -> f32 {
    let mut worst = 0.0f32;
    let t = Instant::now();
    let n = (secs / DT) as usize;
    for _ in 0..n {
        let a = Instant::now();
        s.step(&Input::default());
        worst = worst.max(a.elapsed().as_secs_f32() * 1000.0);
    }
    println!("{label}: strain {:.2} ruined {:.2} standing {} bodies {} maxsag {:.3} | avg {:.2} ms worst {:.1} ms",
        s.strain, s.ruined, s.intact(), format!("{} (biggest {:?})", s.bodies(), s.chunks()), s.sinking(), t.elapsed().as_secs_f32() * 1000.0 / n as f32, worst);
    s.ruined
}

fn trench(s: &mut Sim, a: [f32; 2], b: [f32; 2]) {
    for i in 0..=40 {
        let t = i as f32 / 40.0;
        let p = Vector::new(a[0] + (b[0] - a[0]) * t, -0.95, a[1] + (b[1] - a[1]) * t);
        for _ in 0..3 {
            s.dig(p, 1.0, 1.0);
        }
    }
}

#[test]
fn stands_when_left_alone() {
    let t = Instant::now();
    let mut s = Sim::new();
    println!("setup {:.0} ms", t.elapsed().as_secs_f32() * 1000.0);
    println!("pieces {} bonds {} verts {} tris {}", s.house.pieces.len(), s.house.bonds.len(), s.house.verts.len(), s.house.tris.len() / 3);
    println!("{}", s.report());
    run(&mut s, 5.0, "idle");
    assert_eq!(s.intact(), s.house.pieces.len());
    assert!(s.strain < 0.6);
}

#[test]
fn one_small_tunnel_does_not_drop_it() {
    let mut s = Sim::new();
    trench(&mut s, [0.0, 4.0], [0.0, 1.0]);
    assert!(run(&mut s, 8.0, "one tunnel") < 0.1);
}

#[test]
fn undermining_collapses_in_stages() {
    let mut s = Sim::new();
    trench(&mut s, [-2.6, 2.0], [2.6, 2.0]);
    for i in 0..6 { run(&mut s, 2.0, &format!("front {i}")); }
    trench(&mut s, [-2.5, 2.0], [-2.5, -2.0]);
    for i in 0..5 { run(&mut s, 2.0, &format!("left {i}")); }
    trench(&mut s, [-2.6, -2.0], [2.6, -2.0]);
    for i in 0..5 { run(&mut s, 2.0, &format!("back {i}")); }
    trench(&mut s, [2.5, 2.0], [2.5, -2.0]);
    trench(&mut s, [0.0, 2.0], [0.0, -2.0]);
    for i in 0..6 { run(&mut s, 2.0, &format!("all {i}")); }
    assert!(s.ruined > 0.7);
}

/// Different tunnels should all end in a wreck, not in one lucky case.
#[test]
fn any_two_undermined_sides_bring_it_down() {
    let sides = [([-2.6, 2.0], [2.6, 2.0]), ([-2.5, 2.0], [-2.5, -2.0]), ([-2.6, -2.0], [2.6, -2.0]), ([2.5, 2.0], [2.5, -2.0])];
    for i in 0..4 {
        for j in i + 1..4 {
            let mut s = Sim::new();
            for k in [i, j] { trench(&mut s, sides[k].0, sides[k].1); }
            let r = run(&mut s, 16.0, &format!("sides {i}{j}"));
            assert!(r > 0.7, "sides {i} and {j}: only {r}");
        }
    }
}

/// Plays the way a person would: only mouse look, forward and dig.
#[test]
fn a_mole_can_win_with_normal_controls() {
    let mut s = Sim::new();
    let path = [[0.0, -0.6, 6.2], [0.0, -1.2, 3.5], [-2.5, -1.05, 2.0], [-2.5, -1.05, -2.0], [2.5, -1.05, -2.0], [2.5, -1.05, 2.0], [-2.5, -1.05, 2.0]];
    let (mut won, mut reached, mut stuck, mut tick_worst) = (None, 0, 0, 0.0f32);
    let ticks = (150.0 / DT) as usize;
    for t in 0..ticks {
        if reached < path.len() {
            let to = Vector::from(path[reached]) - s.eye();
            if to.length() < 0.45 {
                println!("mole reached {reached} at {:.0} s, strain {:.2} ruined {:.2}", t as f32 * DT, s.strain, s.ruined);
                reached += 1;
            }
            let yaw = to.x.atan2(-to.z);
            let pitch = (to.y / to.length()).asin();
            let was = s.pos;
            let clock = Instant::now();
            s.step(&Input { forward: 1.0, dig: true, yaw, pitch, ..Default::default() });
            tick_worst = tick_worst.max(clock.elapsed().as_secs_f32() * 1000.0);
            stuck += ((s.pos - was).length() < 0.002) as i32;
        } else {
            s.step(&Input::default());
        }
        assert!(s.pos.is_finite());
        if won.is_none() && s.ruined >= 0.7 {
            won = Some(t as f32 * DT);
            println!("mole won at {:.0} s", t as f32 * DT);
            break;
        }
    }
    println!("mole reached {reached} of {}, stuck ticks {stuck}, worst step {tick_worst:.1} ms, ruined {:.2}, pos {:.1}", path.len(), s.ruined, s.pos);
    // Dig out from wherever the wreck left it.
    for _ in 0..600 {
        s.step(&Input { forward: 1.0, dig: true, pitch: 1.2, yaw: 0.4, ..Default::default() });
    }
    println!("mole after escape {:.1}", s.pos);
    assert!(won.is_some());
}
