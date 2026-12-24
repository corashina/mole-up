//! The words before a fight.

use crate::opening::SceneLine;

/// Beside the key that ends the scene.
pub const SKIP: &str = "Skip";

/// Who speaks, if anybody does, and what they say.
pub fn line<'a>(line: SceneLine<'a>) -> (Option<&'a str>, &'a str) {
    match line {
        SceneLine::Street => (None, "A quiet street. Nobody has thrown anything yet."),
        SceneLine::Quarrel { who, says } => (Some(who), says),
        SceneLine::War { machines: true } => {
            (None, "This means war! Your machines are in the shed.")
        }
        SceneLine::War { machines: false } => (None, "This means war!"),
    }
}

/// While both sides get ready.
pub fn getting_ready(seconds: u32, waiting: usize) -> (String, String) {
    let title = format!("The battle starts in {seconds} s, or when you attack");
    let rest = match waiting {
        0 => String::new(),
        1 => "Your machine is still in the shed".to_owned(),
        _ => format!("{waiting} machines are still in the shed"),
    };
    (title, rest)
}

/// When it starts.
pub const BEGINS: &str = "The battle begins!";
