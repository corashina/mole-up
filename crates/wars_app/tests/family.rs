//! The family in a whole fight, with real houses: what you ask for by looking at something, and what
//! comes of it.

use wars_app::{Fight, Helper, Intent};
use wars_core::{Relative, Who};
use wars_levels::campaign;
use wars_rival::Command;
use wars_sim::{Owner, STEP, Sim, Vector};
use wars_tools::{Event, Item, Kit, Tool};

const GRANDPA: Who = Who::Family(0);

fn fight(yours: Kit) -> Fight {
    let campaign = campaign().expect("the levels load");
    let houses = campaign.pair(0);
    let sim = Sim::new(houses, &campaign.rules);
    let mut fight = Fight::new(sim, houses, &campaign.rules, [yours, Kit::new([])], 1);
    fight.invite(&Relative::ALL.map(|who| Helper { who, rest: 1.0 }));
    fight.step(&Intent::default());
    fight
}

/// Looks at a place, with rocks in the hand.
fn at(fight: &Fight, target: Vector) -> Intent {
    let way = target - fight.sim().person().eye();
    Intent {
        yaw: way.x.atan2(-way.z),
        pitch: way.y.atan2(way.with_y(0.0).length()),
        ..Intent::default()
    }
}

/// Lets time pass, and returns who threw something how often.
fn throws(fight: &mut Fight, seconds: f32) -> [usize; Who::ALL.len()] {
    let mut threw = [0; Who::ALL.len()];
    for _ in 0..(seconds / STEP) as usize {
        fight.step(&Intent::default());
        for event in fight.tool_events() {
            if let Event::Threw { who, .. } = event {
                threw[who.index()] += 1;
            }
        }
    }
    threw
}

#[test]
fn what_you_look_at_decides_what_you_ask_for() {
    let fight = fight(Kit::new([Item::Catapult, Item::Plane]));
    let asks = |target| fight.order(&at(&fight, target));
    let sim = fight.sim();
    let wall = Vector::new(-2.0, 1.5, -8.0);
    let Some(Command::Attack { tool, at: place }) = asks(wall) else {
        panic!("their wall is a target");
    };
    assert_eq!(tool, Tool::Rocks);
    assert!(place.distance(wall) < 3.0, "{place}");
    let them = fight.neighbour(1.0).at + Vector::Y;
    assert_eq!(asks(them), Some(Command::Pester));
    let lawn = sim.person().feet + Vector::new(0.5, 0.0, -2.0);
    assert_eq!(asks(lawn), Some(Command::Machines));
    assert_eq!(asks(Vector::new(2.0, 1.5, 8.0)), Some(Command::Repair));
    assert_eq!(asks(Vector::new(0.0, 90.0, -10.0)), None, "the sky");

    let call = Intent {
        tool: Tool::PLANE,
        ..at(&fight, wall)
    };
    let command = fight.order(&call);
    assert!(
        matches!(
            command,
            Some(Command::Attack {
                tool: Tool::PLANE,
                ..
            })
        ),
        "{command:?}"
    );
}

#[test]
fn grandpa_throws_where_you_point_while_you_do_nothing() {
    let mut fight = fight(Kit::new([]));
    assert_eq!(throws(&mut fight, 5.0)[GRANDPA.index()], 0, "nobody asked");
    let wall = at(&fight, Vector::new(-2.0, 1.5, -8.0));
    assert!(fight.call(Relative::Grandpa, &wall));
    let threw = throws(&mut fight, 40.0);
    assert!(threw[GRANDPA.index()] >= 5, "{threw:?}");
    assert_eq!((threw[0], threw[3]), (0, 0), "nobody asked the others");
    assert!(fight.damage(Owner::Neighbour) > 0.01);
}
