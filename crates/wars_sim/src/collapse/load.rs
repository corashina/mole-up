//! Spreads the weight of the houses over their joints and footings.

use wars_core::GRAVITY;

use super::{CHUNK_PIECES, Collapse, SINK, repair};

/// Each sweep goes this much farther than the balance of one piece, which gets there in fewer.
const RELAX: f32 = 1.5;
/// Sags that change by less than this are in balance, in metres. Rounding alone moves them by a
/// tenth of that for ever. A joint reaches its strength at 45,000 times as much.
const BALANCED: f32 = 2e-7;
/// Steps for which a house stays in balance until the solver leaves it alone. Small changes in the
/// same direction still add up over that time.
const SETTLES: u8 = 60;

/// How far the loads of a house have come to rest. Most of the time nothing changes them, so there
/// is nothing to work out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Rest {
    /// Something has changed since they were in balance, or a large chunk falls.
    Moving {
        /// Steps for which they have been in balance.
        settled: u8,
    },
    /// They are in balance, but a joint may still give way under them.
    Balanced,
    /// Every joint carries its load for good.
    Quiet,
}

impl Default for Rest {
    fn default() -> Self {
        Self::Moving { settled: 0 }
    }
}

/// One piece that the solver moves. The numbers lie close together, because the solver reads all
/// of them many times in each step.
struct Loaded {
    piece: u32,
    /// The end of its springs in [`Loads::springs`]. They begin where those of the one before end.
    end: u32,
    /// Its own weight, in newtons.
    weight: f32,
    /// Of the ground below it and of all its springs together.
    stiffness: f32,
}

/// A joint that has not broken, seen from one of its pieces.
struct Spring {
    other: u32,
    stiffness: f32,
}

/// What [`Collapse::solve`] works on, for one house.
#[derive(Default)]
pub(super) struct Loads {
    pieces: Vec<Loaded>,
    springs: Vec<Spring>,
    /// For every piece, also those that the solver leaves alone.
    sags: Vec<f32>,
}

impl Loads {
    /// Moves one piece to its balance. Returns how far that was.
    fn relax(&mut self, k: usize) -> f32 {
        let Loaded {
            piece,
            end,
            weight,
            stiffness,
        } = self.pieces[k];
        let start = k.checked_sub(1).map_or(0, |before| self.pieces[before].end);
        let mut force = weight;
        for spring in &self.springs[start as usize..end as usize] {
            force += spring.stiffness * self.sags[spring.other as usize];
        }
        let sag = &mut self.sags[piece as usize];
        let change = ((force / stiffness).min(2.0 * SINK) - *sag) * RELAX;
        *sag += change;
        change.abs()
    }

    /// Sweeps over all pieces until they are in balance, at most this many times. Returns how many
    /// it took.
    fn balance(&mut self, sweeps: usize) -> usize {
        let n = self.pieces.len();
        let mut quiet = 0;
        for sweep in 0..sweeps {
            let mut most: f32 = 0.0;
            for k in 0..n {
                most = most.max(self.relax(if sweep % 2 == 0 { k } else { n - 1 - k }));
            }
            // A change that one direction hardly sees can still travel far in the other.
            quiet = if most < BALANCED { quiet + 1 } else { 0 };
            if quiet == 2 {
                return sweep + 1;
            }
        }
        sweeps
    }
}

impl Collapse {
    /// Works out the loads of a house again, because one of its pieces or joints has changed.
    pub(super) fn stir(&mut self, house: usize) {
        self.rest[house] = Rest::default();
        self.looks[house] += 1;
    }

    /// Improves the sag of every piece, by Gauss-Seidel sweeps with over-relaxation, in the houses
    /// that are not in balance.
    pub(super) fn solve(&mut self, sweeps: usize) {
        let mut houses = std::mem::take(&mut self.loads);
        for (house, loads) in houses.iter_mut().enumerate() {
            let Rest::Moving { settled } = self.rest[house] else {
                continue;
            };
            let falls = self.collect_loads(house, loads);
            self.rest[house] = match loads.balance(sweeps) < sweeps && !falls {
                true if settled >= SETTLES => Rest::Balanced,
                true => Rest::Moving {
                    settled: settled + 1,
                },
                false => Rest::default(),
            };
            for loaded in &loads.pieces {
                let piece = loaded.piece as usize;
                self.pieces[piece].sag = loads.sags[piece];
            }
        }
        self.loads = houses;
    }

    /// Returns whether chunks of the house are falling that can still break.
    fn collect_loads(&self, house: usize, loads: &mut Loads) -> bool {
        let mut falls = false;
        loads.pieces.clear();
        loads.springs.clear();
        loads.sags.clear();
        loads.sags.extend(self.pieces.iter().map(|p| p.sag));
        let soil_stiffness = self.soil_stiffness[house];
        for i in self.pieces_of(house) {
            let state = &self.pieces[i];
            falls |= state.body != self.base && state.group > CHUNK_PIECES;
            let mut stiffness = if state.body == self.base {
                (state.footing + state.post) * soil_stiffness
            } else if state.group <= CHUNK_PIECES {
                continue;
            } else if state.touch > 0.0 {
                0.05 * soil_stiffness
            } else {
                0.0
            };
            for link in self.links(i).iter().filter(|link| link.stiffness > 0.0) {
                stiffness += link.stiffness;
                loads.springs.push(Spring {
                    other: link.other as u32,
                    stiffness: link.stiffness,
                });
            }
            if stiffness <= 0.0 {
                continue;
            }
            let share = if state.patched { repair::WEIGHT } else { 1.0 };
            loads.pieces.push(Loaded {
                piece: i as u32,
                end: loads.springs.len() as u32,
                weight: self.structure.pieces[i].mass * GRAVITY * share,
                stiffness,
            });
        }
        falls
    }
}

#[cfg(test)]
mod tests {
    use rapier3d::math::Vector;
    use wars_levels::{PartKind, Plot, campaign};

    use super::{super::Ground, *};
    use crate::{Soil, structure::Structure};

    /// The mansion and your house, with nothing broken.
    fn houses() -> Collapse {
        let campaign = campaign().expect("levels load");
        let houses = campaign.pair(9);
        let plot = Plot::new(houses, &campaign.rules);
        let structure = Structure::new(houses, &plot, &campaign.rules);
        let soil = Soil::new(&plot, &structure.hollows);
        let mut house = Collapse::new(structure, Ground::new(&soil, None));
        house.settle(&soil);
        house
    }

    #[test]
    fn stopping_early_finds_the_same_balance() {
        let mut house = houses();
        let footings = (0..house.pieces.len()).filter(|&i| house.pieces[i].footing > 0.0);
        for i in footings.step_by(3).collect::<Vec<_>>() {
            house.pieces[i].footing = 0.0;
        }
        house.rest = Default::default();
        let mut exact: [Loads; 2] = Default::default();
        for (number, loads) in exact.iter_mut().enumerate() {
            house.collect_loads(number, loads);
            for _ in 0..5000 {
                for k in 0..loads.pieces.len() {
                    loads.relax(k);
                }
            }
        }
        for _ in 0..600 {
            house.solve(super::super::SWEEPS);
        }
        let give = super::super::GIVE;
        for (i, piece) in house.pieces.iter().enumerate() {
            let sag = exact[house.house(i)].sags[i];
            let off = (piece.sag - sag).abs();
            assert!(off < give / 100.0, "piece {i}: {} and not {sag}", piece.sag);
        }
    }

    #[test]
    fn a_house_that_nothing_changes_is_quiet() {
        let mut house = houses();
        for _ in 0..200 {
            house.solve(super::super::SWEEPS);
            assert!(house.wear_bonds().is_empty());
        }
        assert_eq!(house.rest, [Rest::Quiet; 2]);
        // Even if it worked everything out again, it would find the same.
        let mut loads = Loads::default();
        for number in 0..2 {
            house.collect_loads(number, &mut loads);
            loads.balance(500);
            for (i, piece) in house.pieces.iter().enumerate() {
                let off = (loads.sags[i] - piece.sag).abs();
                assert!(off < 1e-5, "piece {i} is off by {off}");
            }
        }
        house.break_bond(0);
        assert_eq!(house.rest, [Rest::default(), Rest::Quiet]);
    }

    #[test]
    fn a_quiet_house_feels_a_hit_as_if_it_had_never_rested() {
        let sags_after_a_hit = |rests: bool| {
            let mut house = houses();
            for step in 0..240 {
                if step == 60 {
                    let wall = (0..house.pieces.len()).find(|&i| {
                        let piece = &house.structure.pieces[i];
                        piece.kind == PartKind::Wall && piece.centre().y > 1.5
                    });
                    let at = house.structure.pieces[wall.expect("a wall")].centre();
                    assert!(house.hit(at, Vector::Z, 3000.0, &mut Vec::new()));
                }
                if !rests {
                    house.rest = Default::default();
                }
                house.solve(super::super::SWEEPS);
                for bond in house.wear_bonds() {
                    house.break_bond(bond);
                }
            }
            let sags = house.pieces.iter().map(|p| p.sag);
            sags.collect::<Vec<_>>()
        };
        let (rested, busy) = (sags_after_a_hit(true), sags_after_a_hit(false));
        for (i, (a, b)) in rested.iter().zip(&busy).enumerate() {
            assert!((a - b).abs() < 1e-5, "piece {i}: {a} and {b}");
        }
    }
}
