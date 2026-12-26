//! What the display says about the family: who is here, what they do, and what the player would ask
//! for now. There is no list of orders. What the player looks at decides.

use wars_core::Relative;
use wars_tools::Tool;

/// As many as can come along.
pub const MOST: usize = Relative::ALL.len();

/// Something that the player can ask one of the family to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(missing_docs, reason = "the names say it all")]
pub enum Order {
    /// Holds what they attack with.
    Attack(Tool),
    /// Keep the neighbour busy with rocks.
    Pester,
    Machines,
    Repair,
}

/// What one of them does now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Task {
    /// They wait to be asked.
    Waits,
    /// Knocked over.
    Down,
    /// They do what the player asked for.
    Does(Order),
    /// The same, but there is nothing to do for the moment.
    Done(Order),
}

/// One of the family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(missing_docs, reason = "the names say it all")]
pub struct Member {
    pub who: Relative,
    pub task: Task,
}

/// Everybody who has come along.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FamilyView {
    /// Empty places come last.
    pub members: [Option<Member>; MOST],
    /// What the player would ask for now, or nothing if there is nothing to do there.
    pub order: Option<Order>,
}

impl FamilyView {
    /// Whether anybody is free to do what the player asks for.
    pub fn waits(&self) -> bool {
        let mut all = self.members.iter().flatten();
        all.any(|one| matches!(one.task, Task::Waits | Task::Done(_)))
    }
}
