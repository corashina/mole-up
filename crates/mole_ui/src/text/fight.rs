//! The words on the display during a fight.

use crate::fight::{
    Animal, Attack, Condition, HouseValues, PhoneLine, Prompt, Readiness, Refusal, ThreatValues,
    Tool, ToolValues,
};

/// Over the player's own house.
pub const YOUR_HOUSE: &str = "Your house";
/// Over the neighbour's house.
pub const THEIR_HOUSE: &str = "Their house";
/// Name of the call on the card of the phone.
pub const PLANE: &str = "Piano by plane";
/// The coins, for screen readers.
pub const COINS: &str = "Coins";
/// The planks, for screen readers.
pub const PLANKS: &str = "Planks";
/// On a tool that has to be repaired.
pub const BROKEN: &str = "Broken";
/// Before what the player has to do when an attack comes.
const RUN: &str = "Get away from here!";

/// Name of a tool.
pub fn tool(tool: Tool) -> &'static str {
    match tool {
        Tool::Rocks => "Rocks",
        Tool::Catapult => "Catapult",
        Tool::Phone => "Phone",
        Tool::Animals(animal) => match animal {
            Animal::Moles => "Moles",
            Animal::Dog => "Dog",
            Animal::Goats => "Goats",
            Animal::Bees => "Bees",
        },
    }
}

/// A place on the tool bar, for screen readers.
pub fn tool_state(values: ToolValues) -> String {
    let name = tool(values.tool);
    let state = match values.readiness {
        Readiness::Broken => "broken",
        Readiness::Waiting(_) => "loading",
        Readiness::OnItsWay(_) => "on its way",
        Readiness::Ready if values.too_expensive => "not enough coins",
        Readiness::Ready => "ready",
    };
    format!("{name}, {state}")
}

/// How much of a house has fallen, and how much ends the fight.
pub fn destroyed(house: HouseValues, target: u8) -> String {
    let percent = house.destroyed_percent;
    if percent >= target {
        return format!("{percent}% down");
    }
    format!("{percent}% of {target}% down")
}

/// How a house is doing.
pub fn condition(condition: Condition) -> String {
    match condition {
        Condition::Whole => "Not a scratch".to_owned(),
        Condition::Holes => "A bit drafty".to_owned(),
        Condition::Battered => "Has seen better days".to_owned(),
        Condition::Trouble => "Nearly gone".to_owned(),
        Condition::Lost => "That was a house".to_owned(),
        Condition::Cracking(1) => "A room is cracking".to_owned(),
        Condition::Cracking(rooms) => format!("{rooms} rooms are cracking"),
    }
}

/// Coins that just came in or went out.
pub fn coins_change(change: i64) -> String {
    match change {
        0 => String::new(),
        ..0 => format!("\u{2212}{}", change.unsigned_abs()),
        1.. => format!("+{change}"),
    }
}

/// What to do with the phone in the hand.
pub fn phone(line: PhoneLine) -> String {
    match line {
        PhoneLine::CoinsMissing(coins) => format!("You are {coins} short. Break something."),
        PhoneLine::PointAtTheirSide => "Look at a place over the fence".to_owned(),
        PhoneLine::ReadyToCall => "Drop it there".to_owned(),
        PhoneLine::OnItsWay(0) => "Look up!".to_owned(),
        PhoneLine::OnItsWay(seconds) => format!("Lands in {seconds}"),
        PhoneLine::Wait => "The line is busy".to_owned(),
    }
}

/// What the use key does here.
pub fn prompt(prompt: Prompt) -> &'static str {
    match prompt {
        Prompt::HoldCatapult => "Use the catapult",
        Prompt::LetGoOfCatapult => "Step away",
        Prompt::RepairCatapult => "Hold to repair",
        Prompt::NailPlanks => "Hold to nail planks",
        Prompt::HoldUpRoom => "Hold to put up a support",
        Prompt::TakePlanks => "Take planks",
    }
}

/// What comes.
pub fn threat(threat: ThreatValues) -> &'static str {
    match threat.attack {
        Attack::Catapult => "Catapult stone",
        Attack::Plane => "Falling piano",
        Attack::Animals(animal) => match animal {
            Animal::Moles => "Moles",
            Animal::Dog => "Thieving dog",
            Animal::Goats => "Hungry goats",
            Animal::Bees => "Bees",
        },
    }
}

/// What to do about it.
pub fn threat_advice(threat: ThreatValues) -> &'static str {
    match threat.attack {
        Attack::Animals(Animal::Moles) => "Throw a rock at the newest molehill",
        Attack::Animals(Animal::Dog | Animal::Goats) => "Throw a rock beside them",
        Attack::Animals(Animal::Bees) => "Run, or put a wall in between",
        Attack::Catapult | Attack::Plane if threat.on_you => RUN,
        Attack::Catapult | Attack::Plane => "It will hit there",
    }
}

/// While the player lies on the ground.
pub fn down(seconds: u8) -> String {
    format!("Up again in {seconds}")
}

/// Why nothing happened.
pub fn refusal(refusal: Refusal) -> &'static str {
    match refusal {
        Refusal::NotEnoughCoins => "Not enough coins. Damage to their house earns more.",
        Refusal::StillLoading => "Still loading.",
        Refusal::Broken => "It is broken. Repair it first.",
        Refusal::CannotMarkThere => "Point at something on their side of the fence.",
        Refusal::NoPlanks => "No planks left. There are more on the pile in your garden.",
        Refusal::PlaneOnItsWay => "One piano at a time, please.",
        Refusal::AnimalsOut => "Your animals are still out. Wait until they are home.",
        Refusal::AnimalsRest => "They are tired. Give them a moment.",
        Refusal::NoWood => "Goats only eat wooden walls.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paying_shows_a_real_minus() {
        assert_eq!(coins_change(-60), "\u{2212}60");
        assert_eq!(coins_change(12), "+12");
        assert_eq!(coins_change(0), "");
    }
}
