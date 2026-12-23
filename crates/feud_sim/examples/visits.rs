//! Shows what the moles bring down, visit after visit.
//! Usage: visits [id of a house | all]

use feud_sim::{Event, Intent, Owner, STEP, Sim, Vector};

const THEM: Owner = Owner::Neighbour;
/// As in the tool: metres along the walls, seconds, and digs in that time.
const REACH: f32 = 4.0;
const DIG: f32 = 8.0;
const DIGS: usize = 24;
/// Seconds until everything has fallen.
const FALLS: f32 = 15.0;

fn wait(sim: &mut Sim, seconds: f32) -> usize {
    let mut fell = 0;
    for _ in 0..(seconds / STEP) as usize {
        sim.step(&Intent::default());
        let falls = |e: &&Event| matches!(e, Event::RoomFell { .. });
        fell += sim.events().iter().filter(falls).count();
    }
    fell
}

fn main() {
    let wanted = std::env::args().nth(1).unwrap_or_else(|| "all".into());
    let campaign = feud_levels::campaign().expect("levels load");
    let houses = campaign
        .houses
        .iter()
        .filter(|h| wanted == "all" || h.id == wanted);
    let corners = [[-9.0, 9.0], [9.0, 9.0], [9.0, -9.0], [-9.0, -9.0]];
    println!("percent of the house after each visit, and rooms that fell in it");
    for house in houses {
        println!("{}", house.id);
        std::thread::scope(|scope| {
            let runs: Vec<_> = (0..4)
                .map(|first| {
                    let rules = &campaign.rules;
                    scope.spawn(move || {
                        let mut sim = Sim::new([house; 2], rules);
                        let feet: Vec<Vector> = sim.footings(THEM).collect();
                        let middle = feet.iter().sum::<Vector>() / feet.len() as f32;
                        let mut line = format!("  from corner {first}:");
                        for visit in 0..4 {
                            let [x, z] = corners[(first + visit) % 4];
                            let near = middle + Vector::new(x, 0.0, z);
                            let Some(corner) = sim.corner(THEM, near) else {
                                break;
                            };
                            let mut fell = 0;
                            for dig in 0..DIGS {
                                let share = |n: usize| REACH * n as f32 / DIGS as f32;
                                sim.undermine(THEM, corner, share(dig), share(dig + 1));
                                fell += wait(&mut sim, DIG / DIGS as f32);
                            }
                            fell += wait(&mut sim, FALLS);
                            let down = sim.damage_share(THEM) * 100.0;
                            line += &format!(" {down:3.0} ({fell})");
                        }
                        line
                    })
                })
                .collect();
            for run in runs {
                println!("{}", run.join().expect("no panic"));
            }
        });
    }
}
