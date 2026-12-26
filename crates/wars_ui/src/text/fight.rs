//! The words on the display during a fight.

use std::borrow::Cow;

use wars_tools::{Cooking, Item, Supply, Way};

use crate::fight::{
    HouseValues, Line, Named, PhoneLine, Prompt, Readiness, Refusal, ThreatValues, Tool, ToolValues,
};

/// On a machine that nobody has switched on.
pub const OFF: &str = "Off";
/// The coins, for screen readers.
pub const COINS: &str = "Coins";
/// The planks, for screen readers.
pub const PLANKS: &str = "Planks";
/// Things for the machines that the player carries, for screen readers.
pub fn supply(supply: Supply) -> &'static str {
    match supply {
        Supply::Stones => "Stones",
        Supply::Potatoes => "Potatoes",
        Supply::Rockets => "Rockets",
    }
}

/// For a block at the right moment. The coins stand beside it.
pub const PERFECT: &str = "Perfect!";

/// What is in a machine.
pub fn ammo([loads, most]: [u8; 2]) -> String {
    format!("{loads}/{most}")
}

/// Before what the player has to do when an attack comes.
const RUN: &str = "Get away!";

/// Name of a tool.
pub fn tool(tool: Tool) -> &'static str {
    match tool {
        Tool::Rocks => "Rocks",
        Tool::Item(item) => item.name(),
    }
}

/// A tool on the display, for screen readers.
pub fn tool_state(values: ToolValues) -> String {
    let name = tool(values.tool);
    let state = match values.readiness {
        Readiness::Broken => "broken",
        Readiness::Waiting(_) => "loading",
        Readiness::OnItsWay(_) => "on its way",
        Readiness::Empty => "empty",
        Readiness::Off => "switched off",
        Readiness::Ready if values.too_expensive => "not enough coins",
        Readiness::Ready => "ready",
    };
    match values.ammo {
        Some(ammo) => format!("{name}, {state}, {}", self::ammo(ammo)),
        None => format!("{name}, {state}"),
    }
}

/// How much of a house is left.
pub fn left(percent: u8) -> String {
    format!("{percent}%")
}

/// A house on the display, for screen readers.
pub fn house(name: &str, house: HouseValues) -> String {
    let left = left(house.left_percent);
    match house.cracking {
        0 => format!("{name}: {left} left"),
        1 => format!("{name}: {left} left, a room is cracking"),
        rooms => format!("{name}: {left} left, {rooms} rooms are cracking"),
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

/// The line above the row.
pub fn line(line: Line) -> String {
    match line {
        Line::Down(seconds) => format!("Up again in {seconds}"),
        Line::Refused(why) => refusal(why).to_owned(),
        Line::Dances => "You have to dance! Run behind a wall.".to_owned(),
        Line::Hidden => "The smoke hides you".to_owned(),
        Line::Quick(seconds) => format!("Well fed! You are quick for {seconds} s"),
        Line::Call(item, line) => phone(item, line),
    }
}

/// What to do with the phone in the hand.
fn phone(item: Item, line: PhoneLine) -> String {
    match line {
        PhoneLine::CoinsMissing(coins) => format!("{coins} coins short"),
        PhoneLine::PointAtTheirSide => "Look over the fence".to_owned(),
        PhoneLine::ReadyToCall => match item {
            Item::Crane => "Hit it there",
            Item::WaterTruck => "Pour it there, best at a corner",
            Item::Pizza => "Order now, they pay",
            Item::Storm => "Let the tornado walk there",
            Item::Thundercloud => "Strike there, best near a machine",
            Item::Hail => "Let it hail there",
            Item::Cyclone => "Turn around this place",
            _ => "Drop it there",
        }
        .to_owned(),
        PhoneLine::OnItsWay(0) => match item {
            Item::Crane | Item::WaterTruck => "Hard at work",
            Item::Pizza => "At their door",
            _ if item.storm().is_some() => "Look at that!",
            _ => "Look up!",
        }
        .to_owned(),
        PhoneLine::OnItsWay(seconds) => match item {
            Item::Pizza => format!("Rings in {seconds}"),
            Item::Storm => format!("Tornado in {seconds}"),
            Item::Thundercloud => format!("Lightning in {seconds}"),
            Item::Hail => format!("Hail in {seconds}"),
            Item::Cyclone => format!("Cyclone in {seconds}"),
            Item::WaterTruck => format!("Pours in {seconds}"),
            _ => format!("Lands in {seconds}"),
        },
        PhoneLine::Wait => "The line is busy".to_owned(),
    }
}

/// What the use key does here. `haul` is what the player has in both arms.
pub fn prompt(prompt: Prompt, haul: Option<Named>) -> Cow<'static, str> {
    let words = match prompt {
        Prompt::HoldMachine(item) => {
            let verb = match item.way() {
                Way::Shield => "Carry",
                _ => "Use",
            };
            return format!("{verb} the {}", item.name().to_lowercase()).into();
        }
        Prompt::Load(item) => return format!("Load the {}", item.name().to_lowercase()).into(),
        Prompt::SwitchOn(item) => {
            return format!("Switch on the {}", item.name().to_lowercase()).into();
        }
        Prompt::LetGo => "Step away",
        Prompt::PutDown => "Put it down here",
        Prompt::Repair => "Hold to repair",
        Prompt::NailPlanks => "Hold to nail planks",
        Prompt::HoldUpRoom => "Hold to put up a support",
        Prompt::TakePlanks => "Take planks",
        Prompt::TakeUp(Item::CardboardHouse) => "Take the cardboard house down",
        Prompt::TakeUp(Item::RemoteCar) => "Pick the car up",
        Prompt::TakeUp(_) => "Roll the rug up",
        Prompt::Cook(Cooking::PutOn) => "Put a sausage on",
        Prompt::Cook(Cooking::TakeOff) => "Take the sausage off once it is golden",
        Prompt::Cook(Cooking::SetUp) => "Set the barbecue up again",
        Prompt::Take(thing) => {
            return format!("Take the {}, {} kg", thing.name, thing.kilograms).into();
        }
        Prompt::PutInto(item) => {
            return format!("Put it in the {}", item.name().to_lowercase()).into();
        }
        Prompt::DropOrThrow => {
            let it = haul.map_or("it".to_owned(), |thing| format!("the {}", thing.name));
            return format!("Put {it} down, or click to throw it").into();
        }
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
        Item::Hose => "Pickle juice",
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
        Item::Storm => "Tornado",
        Item::Trampoline => "Trampoline",
        Item::PaintBalloon => "Paint balloon",
        Item::ButterflyNet => "Butterfly net",
        Item::Rug => "Rug",
        Item::CardboardHouse => "Cardboard house",
        Item::Barbecue => "Barbecue",
        Item::RemoteCar => "Thieving car",
        Item::PartySpeaker => "Party music",
        Item::Thundercloud => "Lightning",
        Item::Hail => "Hail",
        Item::Cyclone => "Cyclone",
    }
}

/// What to do about it. `None` where the name and the arrow say everything.
pub fn threat_advice(threat: ThreatValues) -> Option<&'static str> {
    let advice = match threat.attack {
        Item::Moles => "Throw a rock at the newest molehill",
        Item::Dog | Item::Goats => "Throw a rock beside them",
        Item::RemoteCar => "Throw a rock beside it",
        Item::Bees => "Run, or put a wall in between",
        Item::Storm => "Blow it away with a leaf blower, or run",
        Item::Thundercloud => "Stay away from machines, or blow the cloud away",
        Item::Hail => "Go inside, or blow the cloud away",
        Item::Cyclone => "Go inside, or into its calm middle",
        _ if threat.on_you => RUN,
        Item::Crane | Item::WaterTruck => "Throw rocks at the driver!",
        Item::Pizza => "Go there, or you pay for it",
        Item::TennisMachine => "Keep running, or hide",
        Item::Washer => "Throw rocks at it!",
        Item::Magnet => "It wants your things. Break it!",
        _ => return None,
    };
    Some(advice)
}

/// Why nothing happened.
fn refusal(refusal: Refusal) -> &'static str {
    match refusal {
        Refusal::NotEnoughCoins => "Not enough coins. Damage to their house earns more.",
        Refusal::StillLoading => "Still loading.",
        Refusal::Broken => "It is broken. Repair it first.",
        Refusal::LineBusy => "They are still there from your last call.",
        Refusal::CannotMarkThere => "Point at something on their side of the fence.",
        Refusal::NoPlanks => "No planks left. There are more on the pile in your garden.",
        Refusal::NothingToLoad(item) => match item.supply() {
            Some(Supply::Potatoes) => "Pick up potatoes in your garden first.",
            Some(Supply::Rockets) => "Pick up rockets in your garden first.",
            _ => "Pick up stones in your garden first, or bring something from your house.",
        },
        Refusal::TooBig(Item::Cannon) => {
            "Too big for the cannon. It takes small things up to 30 kg."
        }
        Refusal::TooBig(_) => "Too heavy for the slingshot. It takes things up to 110 kg.",
        Refusal::Full(_) => "It is full. Wait until it has fired.",
        Refusal::PlaneOnItsWay => "One piano at a time, please.",
        Refusal::NothingToSuck => "Point it at furniture in your own house or garden.",
        Refusal::NoMetal => "Nothing there sticks to a magnet.",
        Refusal::AnimalsOut => "They are still out. Wait until they are home.",
        Refusal::AnimalsRest => "They are tired. Give them a moment.",
        Refusal::NoWood => "No wooden wall there, and no planks.",
        Refusal::Raw => "Not golden yet. Wait for the ring.",
        Refusal::NotHeard => "The neighbour can't hear it. Get closer, with no wall in between.",
        Refusal::NoRoom => "No room there. Find free lawn, away from your house.",
        Refusal::NothingForFamily => {
            "Nothing to do there. Look at their house, or at your own things."
        }
    }
}
