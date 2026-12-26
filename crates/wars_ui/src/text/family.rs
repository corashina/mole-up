//! What the display says about the family.

use wars_core::Relative;
use wars_tools::{Item, Tool};

use super::fight::tool;
use crate::family::{Order, Task};

/// What the player calls them.
pub fn name(who: Relative) -> &'static str {
    match who {
        Relative::Grandpa => "Grandpa",
        Relative::Son => "Son",
    }
}

/// What the player would ask for now.
pub fn order(order: Order) -> String {
    match order {
        Order::Attack(with) => format!("Attack: {}", tool(with).to_lowercase()),
        Order::Pester => "Attack the neighbour".to_owned(),
        Order::Machines => "Load the machines".to_owned(),
        Order::Repair => "Repair".to_owned(),
    }
}

/// The same in one word, for the stylesheet.
pub fn state(task: Task) -> &'static str {
    match task {
        Task::Waits => "waits",
        Task::Down => "down",
        Task::Does(_) => "does",
        Task::Done(_) => "done",
    }
}

/// What one of them does now.
pub fn task(task: Task) -> &'static str {
    match task {
        Task::Waits => "Waits for you",
        Task::Down => "Knocked over",
        Task::Does(Order::Attack(Tool::Rocks)) => "Throws rocks",
        Task::Does(Order::Attack(Tool::Item(Item::Slingshot))) => "Shoots",
        Task::Does(Order::Attack(with)) if with.marks() => "Makes the call",
        Task::Does(Order::Attack(_)) => "Attacks",
        Task::Does(Order::Pester) => "Keeps them busy",
        Task::Does(Order::Machines) => "Loads machines",
        Task::Does(Order::Repair) => "Repairs",
        Task::Done(Order::Machines) => "All loaded",
        Task::Done(Order::Repair) => "All repaired",
        Task::Done(_) => "Looks for a target",
    }
}
