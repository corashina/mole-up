//! Stopping an attack at the right moment, by the rules of the player.

use wars_tools::{Attack, Cue, Intent, Item, Mover, Moving, Readiness, Tool, Vec3};

use crate::math::Ground;
use crate::{Character, Doing, Rival, Scene};

/// They stand this close to where something comes down, in metres. The trampoline reaches a little
/// farther.
const CLOSE: f32 = 4.0;
/// They get there this long before the hit, in seconds.
const SPARE: f32 = 0.3;
/// Nobody waits longer than this before they run with a tool, in seconds. Some people are much slower
/// to step aside.
const SLOWEST: f32 = 0.6;
/// They stay on the lawn, which ends this far from the fence, in metres.
const LAWN: f32 = 7.5;
/// They only look at what comes down this soon, in seconds.
const SOON: f32 = 4.0;
/// Seconds before the hit in which a perfect click and one that still helps fall.
const PERFECT: (f32, f32) = (0.15, 0.45);
const NEAR: (f32, f32) = (0.6, 0.95);

/// A net reaches what is lower than this, and they stand this close to its way, in metres.
const HIGH: f32 = 3.2;
const BESIDE: f32 = 1.6;
/// They roll the rug out this far in front of them, in metres, and it takes this long to turn there
/// and do it, in seconds.
const AHEAD: f32 = 2.3;
const ROLLS_OUT: f32 = 0.5;
/// They have the rug out for this long at most, in seconds.
const WAITS: f32 = 5.0;
/// The sign of a click that still helps, as in [`Cue::close`].
const HALF_CLOSED: f32 = 0.55;

/// The tools that need a good moment, in the order in which they think of them.
const TOOLS: [Item; 3] = [Item::Trampoline, Item::ButterflyNet, Item::Rug];

/// Number of an attack: of something in the air, or of something that finds its own way.
type Id = (bool, u32);

/// The ball that somebody still swings in the other garden.
const SWING: Id = (false, u32::MAX);

/// An attack that they want to stop.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Guard {
    id: Id,
    tool: Item,
    /// A bowling ball, which gets another number once it rolls.
    is_ball: bool,
    /// When they see it, and when they give up.
    begins: f32,
    ends: f32,
    /// Where they wait for it, as close as `near` metres, and where they look.
    stand: Vec3,
    near: f32,
    look: Vec3,
    /// They click this long before the hit, in seconds.
    click: f32,
    clicked: bool,
    /// A click was perfect already.
    ripe: bool,
}

/// How somebody could stop an attack.
#[derive(Clone, Copy, Debug)]
struct Chance {
    id: Id,
    tool: Item,
    stand: Vec3,
    near: f32,
    look: Vec3,
    /// Seconds until they must be there.
    left: f32,
}

impl Character {
    /// When they would click before a hit, or `None` if they get it wrong.
    fn click(&self, luck: f32, when: f32) -> Option<f32> {
        let (perfect, near) = self.timing;
        let (first, last) = if luck < perfect {
            PERFECT
        } else if luck < perfect + near {
            NEAR
        } else {
            return None;
        };
        Some(first + (last - first) * when)
    }
}

impl Guard {
    /// Whether they wait for a click that is perfect.
    fn is_perfect(&self) -> bool {
        self.click <= PERFECT.1
    }

    /// Whether they click now, when the sign looks like this.
    fn clicks(&mut self, cue: Option<Cue>) -> bool {
        let perfect = cue.is_some_and(|cue| cue.perfect);
        let late = self.ripe && !perfect;
        self.ripe |= perfect;
        match (self.is_perfect(), self.tool) {
            (true, _) => perfect,
            // Something that runs is on the rug for a short time, so they only miss the end of it.
            (false, Item::Rug) => late && cue.is_some(),
            (false, _) => cue.is_some_and(|cue| !cue.perfect && cue.close > HALF_CLOSED),
        }
    }
}

impl Rival {
    /// Decides once for each new attack whether they will try to stop it, and does so. `None` while
    /// there is nothing to stop.
    pub(crate) fn guard(&mut self, scene: &Scene) -> Option<Intent> {
        let tools = scene.tools;
        if self.helps() {
            return None;
        }
        let owner = self.owner;
        let has = |item: &Item| self.who.likes(*item) > 0.0 && tools.kit(owner).has(*item);
        let mine: Vec<Item> = TOOLS.into_iter().filter(has).collect();
        if mine.is_empty() {
            return None;
        }
        let (attacks, movers) = (tools.attacks(owner), tools.movers(owner));
        let swing = tools.swing(owner);
        let after = self.starts_after();
        let there = |(flies, id): Id| {
            if flies {
                attacks.iter().any(|one| one.flyer.id == id)
            } else {
                id == SWING.1 && swing.is_some() || movers.iter().any(|one| one.id == id)
            }
        };
        self.weighed.retain(|(id, _)| there(*id));
        for tool in mine {
            let chances = attacks
                .iter()
                .filter_map(|one| self.against(tool, one, after));
            let runs = movers
                .iter()
                .filter_map(|one| self.against_mover(tool, one, after));
            let soon = swing.and_then(|swing| self.against(tool, &swing, after));
            let soon = soon.filter(|_| tool == Item::Rug).map(|chance| Chance {
                id: SWING,
                ..chance
            });
            for chance in chances.chain(runs).chain(soon).collect::<Vec<_>>() {
                if !self.weighed.contains(&(chance.id, tool)) {
                    self.weighed.push((chance.id, tool));
                    self.weigh(&chance, tools.readiness(owner, tool));
                }
            }
        }
        let guard = self.guards.filter(|_| !tools.tied(self.me));
        let guard = guard.filter(|guard| {
            // A ball has another number once it rolls.
            let there = there(guard.id) || guard.tool == Item::Rug;
            there && self.time() < guard.ends && tools.holds(self.me).is_none()
        });
        let Some(mut guard) = guard else {
            self.guards = None;
            return self.tidy(scene);
        };
        if self.time() < guard.begins {
            return None;
        }
        let far = self.at.ground_distance(guard.stand) > guard.near;
        if guard.tool == Item::Rug && far && tools.lies(owner, Item::Rug).is_none() {
            // Machines get faster on their way, and nobody has to throw a ball where they aimed at
            // first. So they look again where it goes.
            let ball = attacks.iter().find(|one| one.flyer.load.runs());
            let ball = ball.or(swing.as_ref()).filter(|_| guard.is_ball);
            let mover = movers.iter().find(|one| (false, one.id) == guard.id);
            let again = ball
                .map(|one| self.against(Item::Rug, one, 0.0))
                .or_else(|| mover.map(|one| self.against_mover(Item::Rug, one, 0.0)));
            match again {
                Some(None) => {
                    self.guards = None;
                    return None;
                }
                Some(Some(chance)) => {
                    guard.stand = chance.stand;
                    guard.look = chance.look;
                }
                None => {}
            }
        }
        self.drop_task();
        self.set_doing(Doing::Blocking);
        let there = self.at.ground_distance(guard.stand) <= guard.near;
        if !there && let Some(stand) = self.nav_point(guard.stand) {
            self.go_to(stand, true);
        } else {
            self.turn_to(guard.look);
        }
        let clicks = self.click_now(guard, there, scene);
        Some(Intent {
            tool: Tool::Item(guard.tool),
            fire: clicks,
            ..self.intent()
        })
    }

    /// Whether the button goes down in this step.
    fn click_now(&mut self, mut guard: Guard, there: bool, scene: &Scene) -> bool {
        let tools = scene.tools;
        let clicks = match guard.tool {
            _ if guard.clicked => false,
            Item::Trampoline => {
                let attacks = tools.attacks(self.owner);
                let attack = attacks.iter().find(|a| (true, a.flyer.id) == guard.id);
                attack.is_some_and(|attack| attack.left <= guard.click)
            }
            Item::Rug if tools.lies(self.owner, Item::Rug).is_none() => {
                // The first click only rolls it out.
                self.guards = Some(guard);
                return there && self.looks_at(guard.look) && !self.pressed;
            }
            _ => guard.clicks(tools.cue(self.me)),
        };
        guard.clicked |= clicks;
        self.guards = Some(guard);
        clicks
    }

    /// Takes a rug back that nothing has come over.
    fn tidy(&mut self, scene: &Scene) -> Option<Intent> {
        let lies = scene.tools.lies(self.owner, Item::Rug).is_some();
        let free = scene.tools.holds(self.me).is_none() && !scene.tools.tied(self.me);
        (lies && free).then(|| Intent {
            tool: Tool::Item(Item::Rug),
            fire: !self.pressed,
            ..self.intent()
        })
    }

    fn starts_after(&self) -> f32 {
        self.who.reaction.min(SLOWEST)
    }

    /// Whether a place in their garden is free and at least so far from the fence.
    fn is_on_lawn(&self, at: Vec3, from: f32) -> bool {
        (from..LAWN).contains(&(at.z * self.owner.sign())) && self.is_open(at)
    }

    /// How a tool could stop something in the air.
    fn against(&self, tool: Item, attack: &Attack, reaction: f32) -> Option<Chance> {
        if attack.left >= SOON {
            return None;
        }
        let id = (true, attack.flyer.id);
        match tool {
            Item::Trampoline if attack.is_steep() => Some(Chance {
                id,
                tool,
                stand: attack.lands,
                near: CLOSE,
                look: attack.lands,
                left: attack.left,
            }),
            Item::ButterflyNet if attack.flyer.load.is_light() => {
                self.in_the_way(id, attack.left, |seconds| attack.at(seconds))
            }
            // A ball rolls on from where it comes down.
            Item::Rug if attack.flyer.load.runs() && attack.lands.y < HIGH => {
                let way = attack.flyer.velocity.on_ground();
                self.before(id, attack.lands, way, attack.left - reaction)
            }
            _ => None,
        }
    }

    /// The same for something that finds its own way.
    fn against_mover(&self, tool: Item, mover: &Mover, reaction: f32) -> Option<Chance> {
        let id = (false, mover.id);
        match tool {
            Item::ButterflyNet if mover.what == Moving::Bees => Some(Chance {
                id,
                tool,
                // They come by themselves.
                stand: self.at,
                near: CLOSE,
                look: mover.at,
                left: SOON,
            }),
            Item::ButterflyNet if mover.is_light() => {
                self.in_the_way(id, SOON, |seconds| mover.at + mover.velocity * seconds)
            }
            Item::Rug if mover.runs => self.before(id, mover.at, mover.velocity, -reaction),
            _ => None,
        }
    }

    /// Where to stand with a net so that something flies past: as late on its way as possible.
    fn in_the_way(&self, id: Id, left: f32, at: impl Fn(f32) -> Vec3) -> Option<Chance> {
        const LOOKS: u32 = 20;
        let times = (1..=LOOKS)
            .rev()
            .map(|n| left * n as f32 / LOOKS as f32 - 0.05);
        let own = |place: &(f32, Vec3)| place.1.y < HIGH && self.is_on_lawn(place.1, 1.0);
        let (seconds, place) = times.map(|t| (t, at(t))).find(own)?;
        Some(Chance {
            id,
            tool: Item::ButterflyNet,
            stand: place.on_ground(),
            near: BESIDE,
            look: at(0.0),
            left: seconds,
        })
    }

    /// Where to stand so that something runs over the rug in front of them. It is at `from` after
    /// `wait` seconds.
    fn before(&self, id: Id, from: Vec3, velocity: Vec3, wait: f32) -> Option<Chance> {
        const LOOKS: u32 = 40;
        /// From the fence to the middle of the rug, in metres.
        const FENCE: f32 = 1.8;
        let way = velocity.on_ground();
        let ahead = way.try_normalize()?;
        // A ball may come down on the rug itself.
        let first = if id.0 { 0 } else { 4 };
        let places = (first..=LOOKS).filter_map(|n| {
            let seconds = n as f32 * 0.1;
            let rug = from + way * seconds;
            let stand = (rug + ahead * AHEAD).on_ground();
            let walk = self.at.ground_distance(stand) / self.who.run;
            let left = wait + seconds - ROLLS_OUT;
            let fits = self.is_on_lawn(rug, FENCE) && self.is_on_lawn(stand, FENCE) && walk < left;
            fits.then_some(Chance {
                id,
                tool: Item::Rug,
                stand,
                near: 0.3,
                look: from.on_ground(),
                left,
            })
        });
        // The shorter the walk, the more time is left.
        let walk = |chance: &Chance| self.at.ground_distance(chance.stand);
        places.min_by(|a, b| walk(a).total_cmp(&walk(b)))
    }

    fn weigh(&mut self, chance: &Chance, readiness: Readiness) {
        let (sees, luck, when) = (self.rng.unit(), self.rng.unit(), self.rng.unit());
        let begins = self.time() + self.starts_after();
        let way = (self.at.ground_distance(chance.stand) - chance.near).max(0.0);
        let spare = if chance.tool == Item::Trampoline {
            SPARE
        } else {
            0.0
        };
        let in_time = self.starts_after() + way / self.who.run + spare < chance.left;
        let free = self.guards.is_none() && readiness == Readiness::Ready;
        if !free || !in_time || sees >= self.who.alertness {
            return;
        }
        let click = self.who.click(luck, when);
        self.guards = click.map(|click| Guard {
            id: chance.id,
            tool: chance.tool,
            is_ball: chance.tool == Item::Rug && (chance.id.0 || chance.id == SWING),
            begins,
            ends: self.time() + chance.left + WAITS,
            stand: chance.stand,
            near: chance.near,
            look: chance.look,
            click,
            clicked: false,
            ripe: false,
        });
    }
}
