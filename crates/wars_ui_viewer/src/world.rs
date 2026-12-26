//! A toy fight, just enough to make every part of the display react. The real rules live in the
//! game. You stand at positive z and look along negative z at the neighbour's house.

use wars_tools::Item;
use wars_ui::family::FamilyView;
use wars_ui::fight::{
    Aim, FightView, HouseView, Prompt, Refusal, Threat, Tool, ToolState, ToolView,
};
use wars_ui::guide::Way;

pub type Point = [f32; 3];

/// Part of a house that has to fall.
pub const TARGET: f32 = 0.7;
/// Half the width of a house.
pub const HOUSE_HALF: f32 = 5.0;
/// Height of its walls.
pub const WALLS: f32 = 5.0;
/// From the fence to the front of either house.
pub const FRONT: f32 = 8.0;
/// Where your slingshot stands.
pub const SLINGSHOT: Point = [3.5, 0.0, 3.0];
/// Your pile of planks.
pub const PILE: Point = [-4.5, 0.0, 6.0];
const EYE_M: f32 = 1.65;
const GRAVITY: f32 = 11.0;
const REACH_M: f32 = 2.2;
const FILL_S: f32 = 1.2;
const LOAD_S: f32 = 8.0;
const FALL_S: f32 = 12.0;
const PLANE_PRICE: u32 = 60;
const MOST_PLANKS: u8 = 3;

#[derive(Default)]
pub struct Input {
    pub forward: f32,
    pub right: f32,
    /// The mouse button is down.
    pub fire: bool,
    /// The use key is down.
    pub using: bool,
}

pub struct Stone {
    pub at: Point,
    speed: Point,
    /// Part of a house that it breaks.
    damage: f32,
    pub large: bool,
}

/// Something that comes down on your side.
struct Strike {
    attack: Item,
    place: Point,
    seconds: f32,
}

pub struct World {
    pub feet: Point,
    pub yaw: f32,
    pub pitch: f32,
    pub theirs: f32,
    pub yours: f32,
    /// Holes in either house, for the picture. The ones in yours can be nailed shut.
    pub their_holes: Vec<(Point, f32)>,
    pub your_holes: Vec<(Point, f32)>,
    pub stones: Vec<Stone>,
    /// Seconds until your piano lands, and where.
    pub plane: Option<(f32, Point)>,
    phone_out: bool,
    holding_slingshot: bool,
    slingshot_broken: bool,
    load_s: f32,
    power: f32,
    was_firing: bool,
    was_using: bool,
    work_s: f32,
    down_s: f32,
    coins: u32,
    planks: u8,
    strike: Option<Strike>,
    next_strike_s: f32,
    strikes: u32,
    refusal: Option<Refusal>,
}

impl World {
    pub fn new() -> Self {
        Self {
            feet: [0.0, 0.0, 4.5],
            yaw: 0.0,
            pitch: 0.05,
            theirs: 0.0,
            yours: 0.0,
            their_holes: Vec::new(),
            your_holes: Vec::new(),
            stones: Vec::new(),
            plane: None,
            phone_out: false,
            holding_slingshot: false,
            slingshot_broken: false,
            load_s: 0.0,
            power: 0.0,
            was_firing: false,
            was_using: false,
            work_s: 0.0,
            down_s: 0.0,
            coins: 70,
            planks: 2,
            strike: None,
            next_strike_s: 10.0,
            strikes: 0,
            refusal: None,
        }
    }

    pub fn turn(&mut self, right: f32, up: f32) {
        self.yaw += right;
        self.pitch = (self.pitch + up).clamp(-1.4, 1.4);
    }

    pub fn take_out(&mut self, phone: bool) {
        self.phone_out = phone;
        self.holding_slingshot = false;
        self.power = 0.0;
    }

    pub fn take_refusal(&mut self) -> Option<Refusal> {
        self.refusal.take()
    }

    pub fn eye(&self) -> Point {
        let height = if self.down_s > 0.0 { 0.4 } else { EYE_M };
        [self.feet[0], height, self.feet[2]]
    }

    pub fn look(&self) -> Point {
        let (sin, cos) = self.yaw.sin_cos();
        [
            sin * self.pitch.cos(),
            self.pitch.sin(),
            -cos * self.pitch.cos(),
        ]
    }

    pub fn is_over(&self) -> bool {
        self.theirs >= TARGET || self.yours >= TARGET
    }

    pub fn step(&mut self, seconds: f32, input: &Input) {
        self.fly(seconds);
        self.suffer(seconds);
        self.load_s = (self.load_s - seconds).max(0.0);
        if let Some((left, place)) = &mut self.plane {
            *left -= seconds;
            if *left <= 0.0 {
                let place = *place;
                self.plane = None;
                self.break_theirs([place[0], 3.0, -FRONT], 0.16);
            }
        }
        self.down_s = (self.down_s - seconds).max(0.0);
        if self.down_s > 0.0 || self.is_over() {
            self.power = 0.0;
            self.holding_slingshot = false;
        } else {
            self.walk(seconds, input);
            self.fire(seconds, input.fire);
            self.work(seconds, input.using);
        }
        self.was_firing = input.fire;
        self.was_using = input.using;
    }

    fn walk(&mut self, seconds: f32, input: &Input) {
        if self.holding_slingshot && input.forward == 0.0 && input.right == 0.0 {
            return;
        }
        self.holding_slingshot = false;
        let (sin, cos) = self.yaw.sin_cos();
        let pace = 4.0 * seconds;
        let [x, _, z] = &mut self.feet;
        *x = (*x + (sin * input.forward + cos * input.right) * pace).clamp(-8.0, 8.0);
        *z = (*z + (sin * input.right - cos * input.forward) * pace).clamp(0.6, FRONT - 0.6);
    }

    fn fire(&mut self, seconds: f32, down: bool) {
        let pressed = down && !self.was_firing;
        if self.phone_out && !self.holding_slingshot {
            if pressed {
                self.call();
            }
            return;
        }
        if self.holding_slingshot && self.load_s > 0.0 {
            if pressed {
                self.refusal = Some(Refusal::StillLoading);
            }
            return;
        }
        if down {
            self.power = (self.power + seconds / FILL_S).min(1.0);
        } else if self.power > 0.0 {
            let large = self.holding_slingshot;
            let look = self.look();
            let speed = if large { 9.0 } else { 7.0 } + 12.0 * self.power;
            let lift = if large { 5.0 } else { 1.5 };
            self.stones.push(Stone {
                at: self.eye(),
                speed: [look[0] * speed, look[1] * speed + lift, look[2] * speed],
                damage: if large { 0.07 } else { 0.012 },
                large,
            });
            self.power = 0.0;
            if large {
                self.load_s = LOAD_S;
            }
        }
    }

    fn call(&mut self) {
        let refused = if self.plane.is_some() {
            Some(Refusal::PlaneOnItsWay)
        } else if self.coins < PLANE_PRICE {
            Some(Refusal::NotEnoughCoins)
        } else {
            None
        };
        match (refused, self.marked()) {
            (None, Some(place)) => {
                self.coins -= PLANE_PRICE;
                self.plane = Some((FALL_S, place));
            }
            (refused, _) => self.refusal = refused.or(Some(Refusal::CannotMarkThere)),
        }
    }

    /// The place over the fence that the player looks at.
    fn marked(&self) -> Option<Point> {
        let ([x, y, z], [right, up, back]) = (self.eye(), self.look());
        if back > -0.05 {
            return None;
        }
        let to_house = (z + FRONT) / -back;
        let to_lawn = if up < 0.0 { y / -up } else { f32::INFINITY };
        let far = to_house.min(to_lawn);
        let place = [x + right * far, (y + up * far).max(0.0), z + back * far];
        let near = place[2] < -0.5 && place[0].abs() < HOUSE_HALF + 3.0 && place[1] < WALLS + 3.0;
        near.then_some(place)
    }

    fn prompt(&self) -> Option<Prompt> {
        let near = |place: Point| distance(self.feet, place) < REACH_M;
        if self.holding_slingshot {
            return Some(Prompt::LetGo);
        }
        if near(SLINGSHOT) {
            return Some(if self.slingshot_broken {
                Prompt::Repair
            } else {
                Prompt::HoldMachine(Item::Slingshot)
            });
        }
        let hole = self.your_holes.iter().any(|(hole, _)| near(*hole));
        if hole {
            return Some(Prompt::NailPlanks);
        }
        (near(PILE) && self.planks < MOST_PLANKS).then_some(Prompt::TakePlanks)
    }

    fn work(&mut self, seconds: f32, using: bool) {
        let pressed = using && !self.was_using;
        let Some(prompt) = self.prompt().filter(|_| using) else {
            self.work_s = 0.0;
            return;
        };
        match prompt {
            Prompt::HoldMachine(_) if pressed => self.holding_slingshot = true,
            Prompt::LetGo if pressed => self.holding_slingshot = false,
            Prompt::TakePlanks if pressed => self.planks = MOST_PLANKS,
            Prompt::NailPlanks if self.planks == 0 => {
                if pressed {
                    self.refusal = Some(Refusal::NoPlanks);
                }
            }
            Prompt::NailPlanks | Prompt::Repair => {
                self.work_s += seconds;
                if self.work_s < work_time(prompt) {
                    return;
                }
                self.work_s = 0.0;
                if prompt == Prompt::Repair {
                    self.slingshot_broken = false;
                } else {
                    let feet = self.feet;
                    self.your_holes
                        .retain(|(hole, _)| distance(feet, *hole) >= REACH_M);
                    self.planks -= 1;
                }
            }
            _ => {}
        }
    }

    fn fly(&mut self, seconds: f32) {
        let mut landed = Vec::new();
        self.stones.retain_mut(|stone| {
            stone.speed[1] -= GRAVITY * seconds;
            for (at, speed) in stone.at.iter_mut().zip(stone.speed) {
                *at += speed * seconds;
            }
            let [x, y, z] = stone.at;
            let hit = z < -FRONT && x.abs() < HOUSE_HALF && y < WALLS + 2.0;
            if hit {
                landed.push((stone.at, stone.damage));
            }
            !hit && y > 0.0
        });
        for (at, damage) in landed {
            self.break_theirs(at, damage);
        }
    }

    fn break_theirs(&mut self, at: Point, damage: f32) {
        self.theirs = (self.theirs + damage).min(1.0);
        self.coins += (damage * 400.0) as u32;
        self.their_holes.push((at, damage.sqrt() * 3.0));
    }

    /// The neighbour takes turns: a stone at you, a piano on your house.
    fn suffer(&mut self, seconds: f32) {
        if let Some(strike) = &mut self.strike {
            strike.seconds -= seconds;
            if strike.seconds > 0.0 {
                return;
            }
            let (attack, place) = (strike.attack, strike.place);
            self.strike = None;
            if distance(self.feet, place) < REACH_M {
                self.down_s = 3.0;
            }
            if distance(SLINGSHOT, place) < REACH_M {
                self.slingshot_broken = true;
            }
            if attack == Item::Plane {
                self.yours = (self.yours + 0.12).min(1.0);
                self.your_holes.push((place, 1.0));
            }
            return;
        }
        self.next_strike_s -= seconds;
        if self.next_strike_s > 0.0 || self.is_over() {
            return;
        }
        self.next_strike_s = 7.0;
        self.strikes += 1;
        self.strike = Some(if self.strikes % 2 == 1 {
            Strike {
                attack: Item::Catapult,
                place: self.feet,
                seconds: 3.0,
            }
        } else {
            let x = [-3.0, 2.0, 0.0][self.strikes as usize / 2 % 3];
            Strike {
                attack: Item::Plane,
                place: [x, 0.0, FRONT],
                seconds: 5.0,
            }
        });
    }

    /// The tools, for [`World::view`].
    pub fn tools(&self) -> [ToolView; 3] {
        let slingshot = if self.slingshot_broken {
            ToolState::Broken
        } else {
            ToolState::Waiting {
                left: self.load_s / LOAD_S,
            }
        };
        let plane = self
            .plane
            .map_or(ToolState::Ready, |(seconds, _)| ToolState::OnItsWay {
                seconds,
            });
        let free = !self.holding_slingshot;
        [
            (Tool::Rocks, ToolState::Ready, free && !self.phone_out),
            (Tool::PLANE, plane, free && self.phone_out),
            (
                Tool::Item(Item::Slingshot),
                slingshot,
                self.holding_slingshot,
            ),
        ]
        .map(|(tool, state, in_use)| ToolView {
            tool,
            state,
            in_use,
            price: if tool == Tool::PLANE { PLANE_PRICE } else { 0 },
            ammo: None,
        })
    }

    pub fn view<'a>(&self, tools: &'a [ToolView]) -> FightView<'a> {
        let house = |destroyed| HouseView {
            destroyed,
            cracking: 0,
        };
        FightView {
            yours: house(self.yours),
            theirs: house(self.theirs),
            target: TARGET,
            coins: self.coins,
            planks: Some(self.planks),
            carried: [0; 3],
            haul: None,
            family: FamilyView::default(),
            tools,
            aim: if self.power > 0.0 {
                Aim::Power(self.power)
            } else if self.phone_out && !self.holding_slingshot && self.plane.is_none() {
                Aim::Mark {
                    allowed: self.marked().is_some(),
                }
            } else {
                Aim::Look
            },
            prompt: self
                .prompt()
                .map(|prompt| (prompt, self.work_s / work_time(prompt))),
            threats: [
                self.strike.as_ref().map(|strike| Threat {
                    attack: strike.attack,
                    way: Way::new(self.feet, strike.place, self.yaw),
                    on_you: distance(self.feet, strike.place) < REACH_M,
                    seconds: strike.seconds,
                }),
                None,
                None,
            ],
            down_s: self.down_s,
            cue: None,
            leads_to: None,
            mood: None,
        }
    }
}

fn work_time(prompt: Prompt) -> f32 {
    match prompt {
        Prompt::Repair => 4.0,
        Prompt::HoldUpRoom => 3.0,
        _ => 2.0,
    }
}

fn distance(a: Point, b: Point) -> f32 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}
