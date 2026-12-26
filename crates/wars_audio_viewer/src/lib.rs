//! What the listening page calls. The page is a picture of two houses with a fence between them;
//! this turns clicks on it into the same events that the game will send.
#![cfg(target_arch = "wasm32")]

use js_sys::Float32Array;
use wars_audio::{
    BigTool, Director, Ear, Event, Fight, Ground, Line, Material, Missile, Person, Scene, Side,
    Slider, Sound, Ui, bank,
};
use wars_audio_web::{GameAudio, Speaker};
use wasm_bindgen::prelude::*;
use web_sys::{AudioBuffer, OfflineAudioContext};

/// The names, versions and loudness of all sounds: one `name|takes|looping|decibels` per line.
#[wasm_bindgen]
#[must_use]
pub fn catalogue() -> String {
    let lines: Vec<String> = Sound::ALL
        .iter()
        .map(|s| {
            let spec = s.spec();
            format!(
                "{}|{}|{}|{}",
                s.label(),
                spec.takes,
                spec.looping,
                spec.loudness
            )
        })
        .collect();
    lines.join("\n")
}

/// Number of buffers to generate.
#[wasm_bindgen]
#[must_use]
pub fn item_count() -> usize {
    bank::count()
}

/// Generates one buffer. Works in a worker.
#[wasm_bindgen]
#[must_use]
pub fn render_item(n: usize) -> Vec<f32> {
    bank::render(n)
}

/// The player stands at `x`, a few steps in front of the picture. `stress` belongs to the part of
/// their house that is at `weak_x`, `weak_y`.
fn scene(x: f32, stress: f32, weak: (f32, f32), collapsing: bool, menu: bool) -> (Ear, Scene) {
    (
        Ear {
            at: [x, 1.6, 3.0],
            right: [1.0, 0.0, 0.0],
        },
        Scene {
            tension: 0.0,
            stress,
            weakest: [weak.0, weak.1, 0.0],
            collapsing,
            menu,
        },
    )
}

/// The game's sound as players will hear it.
#[wasm_bindgen]
pub struct Live(GameAudio);

#[wasm_bindgen]
impl Live {
    /// Opens the audio system.
    ///
    /// # Errors
    /// Fails if the browser has no Web Audio.
    #[wasm_bindgen(constructor)]
    pub fn new(seed: u32) -> Result<Live, JsValue> {
        GameAudio::new(seed).map(Self)
    }

    /// Call from a click.
    pub fn unlock(&mut self) {
        self.0.unlock();
    }

    /// Generates sounds for some milliseconds and returns the share that is ready.
    pub fn load(&mut self, milliseconds: f64) -> f32 {
        self.0.load(milliseconds)
    }

    /// Takes over a buffer that a worker generated, and returns the share that is ready.
    ///
    /// # Errors
    /// Fails if the browser is out of memory.
    pub fn store(&mut self, n: usize, samples: &Float32Array) -> Result<f32, JsValue> {
        self.0.store(n, samples)?;
        Ok(self.0.ready())
    }

    /// Memory used by the sounds, in bytes.
    #[must_use]
    pub fn bytes(&self) -> usize {
        self.0.speaker().bytes()
    }

    /// Call when the page is hidden or shown again.
    pub fn visibility(&self) {
        self.0.pause_when_hidden();
    }

    /// Advances by one frame.
    #[expect(clippy::too_many_arguments, reason = "JavaScript passes plain numbers")]
    pub fn frame(
        &mut self,
        dt: f32,
        x: f32,
        stress: f32,
        weak_x: f32,
        weak_y: f32,
        collapsing: bool,
        menu: bool,
    ) {
        let (ear, scene) = scene(x, stress, (weak_x, weak_y), collapsing, menu);
        self.0.update(dt, &ear, &scene);
    }

    /// Reports an event by name. `voice` is the pitch of the neighbour. Returns false for an
    /// unknown one.
    pub fn event(
        &mut self,
        name: &str,
        kind: &str,
        x: f32,
        y: f32,
        amount: f32,
        voice: f32,
    ) -> bool {
        send(self.0.director(), name, kind, [x, y, 0.0], amount, voice)
    }

    /// Plays one sound from the catalogue as it is.
    pub fn play(&mut self, index: usize, take: u8) {
        if let Some(&sound) = Sound::ALL.get(index) {
            self.0.play_raw(sound, take);
        }
    }

    /// The samples of one sound, for drawing it.
    #[must_use]
    pub fn samples(&self, index: usize) -> Option<Vec<f32>> {
        let sound = *Sound::ALL.get(index)?;
        self.0.speaker().buffer(sound, 0)?.get_channel_data(0).ok()
    }

    /// Sets a volume from 0 to 1: `master`, `music` or `effects`.
    pub fn volume(&mut self, slider: &str, position: f32) {
        let slider = match slider {
            "music" => Slider::Music,
            "effects" => Slider::Effects,
            _ => Slider::Master,
        };
        self.0.director().set_volume(slider, position);
    }
}

/// The same sound, rendered to a buffer faster than real time, so that it can be measured.
#[wasm_bindgen]
pub struct Offline {
    context: OfflineAudioContext,
    speaker: Speaker,
    director: Director,
    now: f64,
}

#[wasm_bindgen]
impl Offline {
    /// Prepares a recording of `seconds`.
    ///
    /// # Errors
    /// Fails if the browser has no Web Audio.
    #[wasm_bindgen(constructor)]
    pub fn new(seed: u32, seconds: f32) -> Result<Offline, JsValue> {
        let context = OfflineAudioContext::new_with_number_of_channels_and_length_and_sample_rate(
            2,
            (seconds * 48_000.0) as u32,
            48_000.0,
        )?;
        let mut speaker = Speaker::new(context.clone().unchecked_into())?;
        while speaker.make_next()? {}
        Ok(Self {
            context,
            speaker,
            director: Director::new(seed),
            now: 0.0,
        })
    }

    /// Advances by one frame.
    #[expect(clippy::too_many_arguments, reason = "JavaScript passes plain numbers")]
    pub fn frame(
        &mut self,
        dt: f32,
        x: f32,
        stress: f32,
        weak_x: f32,
        weak_y: f32,
        collapsing: bool,
        menu: bool,
    ) {
        let (ear, scene) = scene(x, stress, (weak_x, weak_y), collapsing, menu);
        let mut commands = Vec::new();
        self.director
            .update(self.now, dt, &ear, &scene, &mut commands);
        self.speaker.apply(&commands, self.now);
        self.now += f64::from(dt);
    }

    /// Reports an event by name. `voice` is the pitch of the neighbour. Returns false for an
    /// unknown one.
    pub fn event(
        &mut self,
        name: &str,
        kind: &str,
        x: f32,
        y: f32,
        amount: f32,
        voice: f32,
    ) -> bool {
        send(&mut self.director, name, kind, [x, y, 0.0], amount, voice)
    }

    /// Renders the recording.
    ///
    /// # Errors
    /// Fails if the browser gives up on the rendering.
    pub async fn finish(self) -> Result<AudioBuffer, JsValue> {
        let buffer = wasm_bindgen_futures::JsFuture::from(self.context.start_rendering()?).await?;
        Ok(buffer.unchecked_into())
    }
}

fn material(name: &str) -> Option<Material> {
    Some(match name {
        "wood" => Material::Wood,
        "brick" => Material::Brick,
        "stone" => Material::Stone,
        "concrete" => Material::Concrete,
        "glass" => Material::Glass,
        "metal" => Material::Metal,
        "roof_tile" => Material::RoofTile,
        _ => return None,
    })
}

fn missile(name: &str) -> Option<Missile> {
    Some(match name {
        "rock" => Missile::Rock,
        "boulder" => Missile::Boulder,
        "piano" => Missile::Piano,
        "bathtub" => Missile::Bathtub,
        "potato" => Missile::Potato,
        "gnome" => Missile::Gnome,
        "ball" => Missile::BowlingBall,
        "pan" => Missile::FryingPan,
        "tennis" => Missile::TennisBall,
        "hail" => Missile::Hailstone,
        "firework" => Missile::Firework,
        "furniture" => Missile::Furniture,
        _ => return None,
    })
}

fn sound(name: &str) -> Option<Sound> {
    Sound::ALL.iter().copied().find(|s| s.label() == name)
}

/// A sound that runs, and its number. The same sound can run a second time as `name/2`.
fn running(name: &str) -> Option<(Sound, u32)> {
    let (label, second) = match name.strip_suffix("/2") {
        Some(label) => (label, 500),
        None => (name, 0),
    };
    sound(label).map(|sound| (sound, sound as u32 + second))
}

fn line(name: &str) -> Option<Line> {
    Some(match name {
        "grumble" => Line::Grumble,
        "throw" => Line::Throw,
        "laugh" => Line::Laugh,
        "angry" => Line::Angry,
        "startled" => Line::Startled,
        "oof" => Line::Oof,
        "despair" => Line::Despair,
        "beaten" => Line::Beaten,
        _ => return None,
    })
}

/// Everything left of the fence, which stands at 0, is the player's.
fn send(
    director: &mut Director,
    name: &str,
    kind: &str,
    at: [f32; 3],
    amount: f32,
    voice: f32,
) -> bool {
    let side = if at[0] < 0.0 {
        Side::Mine
    } else {
        Side::Theirs
    };
    let event = match name {
        "step" => Some(Event::Fight(Fight::Step {
            side,
            ground: if kind == "floor" {
                Ground::Floor
            } else {
                Ground::Lawn
            },
            at,
            strength: amount,
        })),
        "throw" => Some(Event::Fight(Fight::Throw { side, at })),
        // For example "rock:brick", or "piano:lawn".
        "lands" => kind.split_once(':').and_then(|(what, on)| {
            Some(Event::Fight(Fight::Lands {
                missile: missile(what)?,
                on: material(on),
                at,
                energy: amount,
            }))
        }),
        "stopped" => Some(Event::Fight(Fight::Stopped { at })),
        "comes_down" => Some(Event::Fight(Fight::ComesDown {
            at,
            seconds: amount,
        })),
        "warning" => Some(Event::Fight(Fight::Warning {
            tool: match kind {
                "plane" => BigTool::Plane,
                "catapult" => BigTool::Catapult,
                _ => BigTool::Other,
            },
            at,
            voice,
            seconds: amount,
        })),
        // `kind` is the name in the catalogue.
        "makes" => sound(kind).map(|sound| {
            Event::Fight(Fight::Makes {
                sound,
                at,
                force: 1.0,
                pitch: amount,
            })
        }),
        "announces" => sound(kind).map(|sound| {
            Event::Fight(Fight::Announces {
                sound,
                at,
                seconds: amount,
            })
        }),
        // `voice` is the wait in seconds.
        "sings" => sound(kind).map(|sound| {
            Event::Fight(Fight::Sings {
                sound,
                at,
                pitch: amount,
                after: voice,
            })
        }),
        "runs" => running(kind).map(|(sound, id)| {
            Event::Fight(Fight::Runs {
                id,
                sound,
                at,
                pitch: amount,
                level: voice,
            })
        }),
        "stops" => running(kind).map(|(_, id)| Event::Fight(Fight::Stops { id })),
        "greets" => Person::ALL
            .get(amount as usize)
            .map(|&who| Event::Fight(Fight::Greets { who, at })),
        "winding" => Some(Event::Fight(Fight::Winding { side, at })),
        "wound" => Some(Event::Fight(Fight::Wound {
            side,
            at,
            ready: true,
        })),
        "fires" => Some(Event::Fight(Fight::Fires { side, at })),
        "machine_breaks" => Some(Event::Fight(Fight::MachineBreaks { at })),
        "machine_hit" => Some(Event::Fight(Fight::MachineHit { at })),
        "mended" => Some(Event::Fight(Fight::Mended { at })),
        "phone" => Some(Event::Fight(Fight::PhoneCall { side, at })),
        // A plane crosses the fence, so its owner has to be named.
        "plane" | "plane_gone" => {
            let side = if kind == "mine" {
                Side::Mine
            } else {
                Side::Theirs
            };
            Some(Event::Fight(if name == "plane" {
                Fight::PlaneAt { side, at }
            } else {
                Fight::PlaneGone { side }
            }))
        }
        // `kind` is "perfect" for a click that is right now, or for a block that was.
        "cue" => Some(Event::Fight(Fight::Cue {
            close: amount,
            perfect: kind == "perfect",
        })),
        "cue_ends" => Some(Event::Fight(Fight::CueEnds)),
        "pays" => Some(Event::Fight(Fight::Pays {
            perfect: kind == "perfect",
        })),
        "hammer" => Some(Event::Fight(Fight::Hammer { at })),
        "room_cracks" => Some(Event::Fight(Fight::RoomCracks { side, at })),
        "room" => Some(Event::Fight(Fight::RoomFalls {
            side,
            at,
            size: amount,
        })),
        "knocked_over" => Some(Event::Fight(Fight::KnockedOver { side, at, voice })),
        "says" => line(kind).map(|line| Event::Fight(Fight::Says { line, at, voice })),
        "won" => Some(Event::Fight(Fight::Won {
            neighbour: at,
            voice,
        })),
        "lost" => Some(Event::Fight(Fight::Lost {
            neighbour: at,
            voice,
        })),
        "break" => material(kind).map(|material| Event::Break {
            material,
            at,
            pieces: amount as u32,
        }),
        "impact" => material(kind).map(|material| Event::Impact {
            material,
            at,
            energy: amount,
        }),
        "collapse" => Some(Event::Collapse { at, size: amount }),
        "coin" => Some(Event::Ui(Ui::Coin)),
        "buy" => Some(Event::Ui(Ui::Buy)),
        _ => None,
    };
    event.map(|event| director.event(event)).is_some()
}
