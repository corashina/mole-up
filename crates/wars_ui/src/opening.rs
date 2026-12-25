//! What shows before a fight: the words of the scene, and then how long both sides get ready.

/// The state of this frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OpeningView<'a> {
    /// The fight goes on, or there is none.
    #[default]
    Nothing,
    /// The scene covers the display.
    Scene(Option<SceneLine<'a>>),
    /// The neighbour holds fire for at most so many seconds. `waiting` machines of the player are
    /// still in the shed.
    GettingReady {
        /// Whole seconds.
        seconds: u32,
        /// How many machines.
        waiting: usize,
    },
    /// Right after that.
    Begins,
}

/// What is said in the scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneLine<'a> {
    /// Before anything happens.
    Street,
    /// The neighbour complains.
    Quarrel {
        /// What people call them.
        who: &'a str,
        /// Their words.
        says: &'a str,
    },
    /// After the window is broken.
    War {
        /// Whether machines wait in the shed.
        machines: bool,
    },
}
