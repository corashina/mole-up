//! The browser page: start-up, frame loop and the wiring between the game crates.
//!
//! | File | What it does |
//! |---|---|
//! | `fight` | One fight: the simulation, the tools and the neighbour, step by step, and who wins |
//! | `family` | Your family, who do what you ask, and what you would ask now |
//! | `animals` | What animals do to the houses, and how they look |
//! | `dust` | Clouds of dust and chips for what happens in a step |
//! | `blasts` | The look of everything that goes off, and of what lingers |
//! | `hands` | What your own hands do in the picture |
//! | `opening` | The scene before a fight |
//! | `truce` | The time in which both sides carry their machines out |
//! | `playing` | A fight with its sound, its hints for new players and how it feels |
//! | `display` | What the display shows of a fight |
//! | `lead` | The way to what the player chose in the arsenal |
//! | `loading` | Builds a fight in small parts, behind a sign |
//! | `view`, `things` | Hands a fight to the renderer |
//! | `obstacles` | What people run into besides walls and furniture |
//! | `tumble` | Limp bodies for the renderer, and the camera during your own fall |
//! | `neighbours` | The body and the voice of whoever lives in a house |
//! | `weather` | The sky over a fight, with the storms that somebody orders |
//! | `controls`, `career` | What the player wants, and what they have won |
//! | `page` | The browser: start-up and the frame loop |
//! | `menus`, `speaker`, `state` | Parts of the page: menus, sound, and what tests can read |
//!
//! A new part gets a file of its own. Then the files that many people change, `fight`, `playing`
//! and `page`, need only a line or two for it.

mod animals;
mod blasts;
pub mod career;
mod carried;
mod controls;
mod display;
mod dust;
mod family;
mod fight;
mod hands;
mod lead;
mod loading;
#[cfg(target_arch = "wasm32")]
mod menus;
mod neighbours;
pub mod obstacles;
pub mod opening;
#[cfg(target_arch = "wasm32")]
mod page;
mod playing;
#[cfg(target_arch = "wasm32")]
mod speaker;
#[cfg(target_arch = "wasm32")]
mod state;
mod things;
mod truce;
mod tumble;
mod view;
mod weather;

pub use controls::{Controls, Intent};
pub use display::{Display, before_fight};
pub use dust::Dust;
pub use family::{Family, Helper};
pub use fight::Fight;
pub use loading::{Loading, Progress, Start};
pub use playing::Playing;
pub use view::View;
pub use weather::Sky;
