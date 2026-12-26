//! Somebody of your family, who does what you ask for. They walk, aim, step aside and repair like
//! the neighbour, but they never choose for themselves what to do: they wait for a [`Command`].

use wars_tools::{Item, JobKind, Readiness, Tool, Vec3, Way, Weapon, Who, World};

use crate::mind::Wish;
use crate::rival::{EYES, Practice, Task, sees_wall, weapon};
use crate::{Character, Rival, Scene, Yard};

/// They attack what still stands this close to the place that you showed them, in metres.
pub(crate) const AROUND: f32 = 2.2;
/// Share of the wait between two activities that is left after something quick, so that they do not
/// stand around between two stones for the catapult.
const NEXT: f32 = 0.3;

/// What you ask somebody of your family to do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    /// Attack this place at the neighbour's until nothing stands there any more. They throw rocks
    /// while the tool is not ready.
    Attack { tool: Tool, at: Vec3 },
    /// Throw rocks at the neighbour, who then does nothing else.
    Pester,
    /// Gather for the machines, load them, switch them on and repair them.
    Machines,
    /// Hold up rooms and nail planks over holes.
    Repair,
}

impl Command {
    /// An attack with a tool, or with rocks if they do not use that tool.
    #[must_use]
    pub fn attack(tool: Tool, at: Vec3) -> Self {
        let knows = |item: Item| item != Item::PaintBalloon && weapon(item).is_some();
        let tool = match tool {
            Tool::Item(item) if !knows(item) => Tool::Rocks,
            _ => tool,
        };
        Self::Attack { tool, at }
    }
}

impl Character {
    /// Slow, and sits down between two throws, but hits what he aims at.
    #[must_use]
    pub fn grandpa() -> Self {
        Self {
            walk: 1.5,
            run: 2.8,
            rest: (8.0, 8.0),
            spread: 1.6,
            learning: 0.6,
            reaction: 0.7,
            ..Self::helper()
        }
    }

    /// Quick on his feet, but throws all over the place.
    #[must_use]
    pub fn son() -> Self {
        Self {
            walk: 3.4,
            run: 4.6,
            rest: (6.5, 6.5),
            spread: 4.0,
            learning: 0.8,
            reaction: 0.3,
            ..Self::helper()
        }
    }

    // Long rests, because a fight with both must not be more than a quarter shorter. The example
    // `duel` measures that.
    fn helper() -> Self {
        Self {
            alertness: 0.9,
            repair_pause: Some(0.0),
            likes: MACHINES,
            ..Self::average()
        }
    }
}

/// In which order they look after your machines: the ones that do the most come first.
const MACHINES: &[(&str, f32)] = &[
    ("catapult", 0.9),
    ("cannon", 0.8),
    ("fireworks", 0.75),
    ("laser", 0.7),
    ("lawnmower", 0.65),
    ("washer", 0.6),
    ("tennis_machine", 0.55),
    ("magnet", 0.5),
];

impl Rival {
    /// Somebody of your family, by the number of [`Who::family`]. `yard` is your side.
    #[must_use]
    pub fn helper(number: usize, who: Character, yard: Yard, seed: u64) -> Self {
        let me = Who::family(number);
        let mut helper = Self::new(me.side(), who, yard, seed);
        helper.me = me;
        helper
    }

    /// Asks a helper to do something from now on, instead of what they do.
    pub fn ask(&mut self, command: Command) {
        if self.command != Some(command) {
            self.command = Some(command);
            self.idle = false;
            self.drop_task();
        }
    }

    /// Tells a helper where you and the others of the family are, so that nobody throws at them.
    pub fn mind(&mut self, friends: impl IntoIterator<Item = Vec3>) {
        self.friends.clear();
        self.friends.extend(friends);
    }

    /// Whether they were asked for something, and there is nothing to do about it now.
    #[must_use]
    pub fn is_idle(&self) -> bool {
        self.command.is_some() && self.idle
    }

    /// What a helper was asked to do, until it is done.
    #[must_use]
    pub fn command(&self) -> Option<Command> {
        self.command
    }

    pub(crate) fn helps(&self) -> bool {
        !self.me.is_main()
    }

    /// The next thing to do for what they were asked. `None` while there is nothing to do.
    pub(crate) fn obey(&mut self, scene: &Scene, world: &impl World) -> Option<Task> {
        let command = self.command?;
        if command != Command::Repair
            && let Some(at) = self.painted(scene)
        {
            let tool = match command {
                Command::Attack { tool, .. } if !tool.marks() => tool,
                _ => Tool::Rocks,
            };
            let task = self.attack(tool, at, scene, world);
            if task.is_some() {
                return task;
            }
        }
        match command {
            Command::Attack { tool, at } => self.attack(tool, at, scene, world),
            Command::Pester => {
                let (at, _) = self.seen_foe.filter(|_| !scene.foe.safe)?;
                let chest = at + Vec3::Y * 0.9;
                let stand = self.place_for(Weapon::Rocks, chest, world);
                Some(self.task(Wish::RockAtFoe, stand, chest, scene))
            }
            Command::Machines => self.look_after(scene),
            Command::Repair => self.repair(scene),
        }
    }

    fn attack(&mut self, tool: Tool, at: Vec3, scene: &Scene, world: &impl World) -> Option<Task> {
        let item = match tool {
            Tool::Item(item) if self.can_use(item, scene) => Some(item),
            _ => None,
        };
        // Everything that is called goes where you pointed, and one call is enough.
        if let Some(item) = item.filter(|item| item.marks()) {
            let sees = |spot: &Vec3| sees_wall(world, *spot + EYES, at);
            let stand = [self.at, self.start].into_iter().find(sees);
            let stand = stand.unwrap_or(self.start);
            let tool = Tool::Rocks;
            self.command = Some(Command::Attack { tool, at });
            return Some(self.task(Wish::Use(item), stand, at, scene));
        }
        if item.is_none()
            && let Some(decoy) = self.fooled(scene)
        {
            let stand = self.place_for(Weapon::Rocks, decoy, world);
            return Some(self.task(Wish::RockAtHouse, stand, decoy, scene));
        }
        let far = |target: &Vec3| target.distance(at);
        let targets = scene.targets.iter().copied();
        let nearest = targets.min_by(|a, b| far(a).total_cmp(&far(b)));
        let Some(target) = nearest.filter(|target| far(target) < AROUND) else {
            // Done. They look at you for the next place.
            self.command = None;
            return None;
        };
        if self.house_practice.spot.distance(target) > AROUND {
            self.house_practice = Practice {
                spot: target,
                shots: 0,
            };
        }
        let (wish, stand) = match item {
            Some(item) if item.way() == Way::Machine => {
                (Wish::Use(item), self.machine_spot(scene, item)?)
            }
            Some(item) => (
                Wish::Use(item),
                self.place_for(weapon(item)?, target, world),
            ),
            None => (
                Wish::RockAtHouse,
                self.place_for(Weapon::Rocks, target, world),
            ),
        };
        Some(self.task(wish, stand, target, scene))
    }

    /// Where they are, if they can hit the target from there.
    fn place_for(&mut self, weapon: Weapon, target: Vec3, world: &impl World) -> Vec3 {
        if self.can_hit(weapon, self.at, target, world) {
            self.at
        } else {
            self.throwing_spot(weapon, target, world)
        }
    }

    /// Whether they know a tool, and it is ready, free and paid for.
    fn can_use(&self, item: Item, scene: &Scene) -> bool {
        let (tools, side) = (scene.tools, self.owner);
        let free = tools.user(side, item).is_none_or(|user| user == self.me);
        tools.kit(side).has(item)
            && weapon(item).is_some()
            && tools.readiness(side, item) == Readiness::Ready
            && (free || item.way() != Way::Machine)
            && (!item.marks() || scene.coins >= tools.price(side, item))
    }

    fn look_after(&mut self, scene: &Scene) -> Option<Task> {
        if let Some((job, spot)) = self.nearest_job(scene, JobKind::Machine) {
            let mut task = self.task(Wish::FixMachine, spot, job.at, scene);
            task.job = Some(job);
            return Some(task);
        }
        let errands = self.errands(scene);
        let (wish, _) = errands.into_iter().max_by(|a, b| a.1.total_cmp(&b.1))?;
        let stand = match wish {
            Wish::Gather(supply) => self.nearest_supply(scene, supply)?,
            Wish::Load(item) | Wish::SwitchOn(item) => self.machine_spot(scene, item)?,
            _ => return None,
        };
        Some(self.task(wish, stand, stand, scene))
    }

    fn repair(&mut self, scene: &Scene) -> Option<Task> {
        let job = |kind| self.nearest_job(scene, kind);
        let hole = job(JobKind::Hole);
        let (wish, (job, spot)) = if let Some(room) = job(JobKind::Cracking) {
            (Wish::SaveRoom, room)
        } else if hole.is_some() && scene.tools.planks(self.me) == 0 {
            if !scene.tools.has_pile(self.owner) {
                return None;
            }
            let pile = self.nav_point(scene.tools.pile(self.owner))?;
            return Some(self.task(Wish::FetchPlanks, pile, pile, scene));
        } else {
            (Wish::FixHole, hole?)
        };
        let mut task = self.task(wish, spot, job.at, scene);
        task.job = Some(job);
        Some(task)
    }

    fn task(&self, wish: Wish, stand: Vec3, target: Vec3, scene: &Scene) -> Task {
        Task::new(
            wish,
            stand,
            target,
            scene.tools.planks(self.me),
            self.time(),
        )
    }

    /// Between two things they stay where they are, and without an order they walk home.
    pub(crate) fn wait_for_orders(&mut self) {
        if self.command.is_some() || self.go_to(self.start, false) {
            self.stand_ready();
        }
    }
}

/// Share of the usual wait after a task for somebody who helps.
pub(crate) fn rest_after(wish: Wish) -> f32 {
    match wish {
        Wish::RockAtHouse | Wish::RockAtFoe | Wish::Use(_) => 1.0,
        Wish::Gather(_) => 0.05,
        _ => NEXT,
    }
}
