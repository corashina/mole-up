//! The words on the display during a fight.

use std::borrow::Cow;

use wars_tools::{Item, Way};

use crate::fight::{
    Condition, HouseValues, PhoneLine, PhoneValues, Prompt, Readiness, Refusal, ThreatValues, Tool,
    ToolValues,
};

/// Over the player's own house.
pub const YOUR_HOUSE: &str = "Your house";
/// Over the neighbour's house.
pub const THEIR_HOUSE: &str = "Their house";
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
        Tool::Item(item) => item.name(),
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

/// Coins for a call.
pub fn price(coins: u32) -> String {
    match coins {
        0 => "Free".to_owned(),
        _ => coins.to_string(),
    }
}

/// What to do with the phone in the hand.
pub fn phone(PhoneValues { item, line, .. }: PhoneValues) -> String {
    match line {
        PhoneLine::CoinsMissing(coins) => format!("You are {coins} short. Break something."),
        PhoneLine::PointAtTheirSide => "Look at a place over the fence".to_owned(),
        PhoneLine::ReadyToCall => match item {
            Item::Crane => "Hit it there",
            Item::WaterTruck => "Pour it there, best at a corner",
            Item::Pizza => "Order now, they pay",
            _ => "Drop it there",
        }
        .to_owned(),
        PhoneLine::OnItsWay(0) => match item {
            Item::Crane | Item::WaterTruck => "Hard at work",
            Item::Pizza => "At their door",
            _ => "Look up!",
        }
        .to_owned(),
        PhoneLine::OnItsWay(seconds) => match item {
            Item::Pizza => format!("Rings in {seconds}"),
            Item::WaterTruck => format!("Pours in {seconds}"),
            _ => format!("Lands in {seconds}"),
        },
        PhoneLine::Wait => "The line is busy".to_owned(),
    }
}

/// What the use key does here.
pub fn prompt(prompt: Prompt) -> Cow<'static, str> {
    let words = match prompt {
        Prompt::HoldMachine(item) => {
            let verb = match item.way() {
                Way::Shield => "Carry",
                _ => "Use",
            };
            return format!("{verb} the {}", item.name().to_lowercase()).into();
        }
        Prompt::LetGo => "Step away",
        Prompt::PutDown => "Put it down here",
        Prompt::Repair => "Hold to repair",
        Prompt::NailPlanks => "Hold to nail planks",
        Prompt::HoldUpRoom => "Hold to put up a support",
        Prompt::TakePlanks => "Take planks",
        Prompt::OpenDoor => "Open the door",
        Prompt::CloseDoor => "Close the door",
    };
    words.into()
}

/// What comes.
pub fn threat(threat: ThreatValues) -> &'static str {
    match threat.attack {
        Item::Catapult => "Catapult stone",
        Item::Plane => "Falling piano",
        Item::Crane => "Wrecking ball",
        Item::WaterTruck => "Water truck",
        Item::Pizza => "Pizza at your door",
        Item::Gnomes => "Garden gnome",
        Item::BowlingBall => "Bowling ball",
        Item::FryingPan => "Flying pan",
        Item::Slingshot => "Flower pot",
        Item::Fireworks => "Fireworks",
        Item::Lawnmower => "Runaway lawnmower",
        Item::Hose => "Water",
        Item::LeafBlower => "Wind",
        Item::Cannon => "Potatoes",
        Item::Laser => "Laser beam",
        Item::Mattress | Item::Mirror => "Shield",
        Item::TennisMachine => "Tennis balls",
        Item::Vacuum => "Flying furniture",
        Item::Washer => "Jumping washing machine",
        Item::Magnet => "Giant magnet",
        Item::Moles => "Moles",
        Item::Dog => "Thieving dog",
        Item::Goats => "Hungry goats",
        Item::Bees => "Bees",
    }
}

/// What to do about it.
pub fn threat_advice(threat: ThreatValues) -> &'static str {
    match threat.attack {
        Item::Moles => "Throw a rock at the newest molehill",
        Item::Dog | Item::Goats => "Throw a rock beside them",
        Item::Bees => "Run, or put a wall in between",
        _ if threat.on_you => RUN,
        Item::Crane | Item::WaterTruck => "Throw rocks at the driver!",
        Item::Pizza => "Go there, or you pay for it",
        Item::TennisMachine => "Keep running, or hide",
        Item::Washer => "Throw rocks at it!",
        Item::Magnet => "It wants your things. Break it!",
        _ => "It will hit there",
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
        Refusal::LineBusy => "They are still there from your last call.",
        Refusal::CannotMarkThere => "Point at something on their side of the fence.",
        Refusal::NoPlanks => "No planks left. There are more on the pile in your garden.",
        Refusal::PlaneOnItsWay => "One piano at a time, please.",
        Refusal::NothingToSuck => "Point it at furniture in your own house or garden.",
        Refusal::NoMetal => "Nothing there sticks to a magnet.",
        Refusal::AnimalsOut => "They are still out. Wait until they are home.",
        Refusal::AnimalsRest => "They are tired. Give them a moment.",
        Refusal::NoWood => "No wooden wall there, and no planks.",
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
