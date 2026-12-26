//! The functions the viewer page calls.

use crate::fight::Fight;
use crate::scenes::{self, Scene};
use glam::Vec3;
use wars_core::Owner;
use wasm_bindgen::prelude::*;
use web_sys::{HtmlCanvasElement, WebGl2RenderingContext, WebGlContextAttributes};

#[wasm_bindgen]
pub struct Viewer {
    context: WebGl2RenderingContext,
    fight: Fight,
    houses: [usize; 2],
    scene: Scene,
}

fn fail(e: impl std::fmt::Debug) -> JsError {
    JsError::new(&format!("{e:?}"))
}

#[wasm_bindgen]
impl Viewer {
    #[wasm_bindgen(constructor)]
    pub fn new(canvas: &HtmlCanvasElement) -> Result<Viewer, JsError> {
        std::panic::set_hook(Box::new(|panic| {
            web_sys::console::error_1(&panic.to_string().into());
        }));
        let a = WebGlContextAttributes::new();
        a.set_antialias(true);
        a.set_alpha(false);
        let context = canvas
            .get_context_with_context_options("webgl2", &a)
            .map_err(fail)?
            .ok_or_else(|| JsError::new("This browser has no WebGL2"))?
            .dyn_into::<WebGl2RenderingContext>()
            .map_err(fail)?;
        // The brick cottage and the garden shed, as in the first fight.
        let houses = [2, 0];
        let gl = glow::Context::from_webgl2_context(context.clone());
        Ok(Viewer {
            fight: Fight::new(gl, houses).map_err(fail)?,
            context,
            houses,
            scene: scenes::find("fight"),
        })
    }

    /// Builds both houses again. They count from 1.
    pub fn houses(&mut self, yours: usize, theirs: usize) -> Result<(), JsError> {
        self.houses = [yours, theirs].map(|n| n.max(1) - 1);
        self.rebuild()
    }

    pub fn rebuild(&mut self) -> Result<(), JsError> {
        let gl = glow::Context::from_webgl2_context(self.context.clone());
        self.fight = Fight::new(gl, self.houses).map_err(fail)?;
        Ok(())
    }

    /// Moves the camera to a scene by its name.
    pub fn show(&mut self, name: &str) {
        self.scene = scenes::find(name);
    }

    /// Presses a button, or tells the neighbour what to do.
    pub fn act(&mut self, name: &str) {
        self.fight.act(name);
    }

    /// Changes the neighbour. They count from 0 in the order of the houses, and then come Grandpa
    /// and the son.
    pub fn invite(&mut self, number: usize) {
        self.fight.invite(number);
    }

    pub fn turn(&mut self, dx: f32, dy: f32) {
        let s = &mut self.scene;
        let (low, high) = if s.inside { (-1.2, 1.2) } else { (0.02, 1.4) };
        s.yaw -= dx;
        s.pitch = (s.pitch + dy).clamp(low, high);
    }

    pub fn zoom(&mut self, k: f32) {
        self.scene.distance = (self.scene.distance * k).clamp(1.5, 45.0);
    }

    /// Aims the camera at a point, for close-up checks. A distance of 0 puts the eye there.
    pub fn look(&mut self, x: f32, y: f32, z: f32, yaw: f32, pitch: f32, distance: f32) {
        self.scene = Scene {
            at: Vec3::new(x, y, z),
            yaw,
            pitch,
            distance,
            ..self.scene
        };
    }

    /// Where the middle of the neighbour is, for a camera that follows them.
    pub fn neighbour(&self) -> Vec<f32> {
        self.fight.neighbour().to_vec()
    }

    /// Switches the light in the air and the glow, to compare.
    pub fn rich(&mut self, on: bool) {
        self.fight.rich = on;
    }

    /// Shows the old sky with flat clouds, to compare.
    pub fn plain_sky(&mut self, plain: bool) {
        self.fight.plain_sky(plain);
    }

    /// Paints so many tiles of the sky in each frame, to have it ready sooner.
    pub fn clouds(&mut self, tiles: f32) {
        self.fight.clouds = tiles;
    }

    /// Shows a storm as it is some seconds after the call: over the neighbour's house, or over
    /// yours. The kinds are "tornado", "thunder", "hail" and "cyclone". Below 0 it ends.
    pub fn storm(&mut self, yours: bool, kind: &str, age: f32) {
        let over = if yours { Owner::You } else { Owner::Neighbour };
        let storm = (crate::sky::find(kind), age);
        self.fight.sky.storm(over, (age >= 0.0).then_some(storm));
    }

    /// Triangles and draw calls of the last frame.
    pub fn stats(&self) -> Vec<u32> {
        let stats = self.fight.stats();
        vec![stats.triangles, stats.draws]
    }

    pub fn frame(&mut self, dt: f32, width: u32, height: u32) -> Result<(), JsError> {
        let s = self.scene;
        let mut eye = s.at;
        if !s.inside {
            // Narrow screens need more distance to fit the same width.
            let fit = (1.25 * height as f32 / width.max(1) as f32).max(1.0);
            let back = Vec3::new(
                s.yaw.sin() * s.pitch.cos(),
                s.pitch.sin(),
                s.yaw.cos() * s.pitch.cos(),
            );
            eye += back * s.distance * fit;
        }
        let look = (-s.yaw, -s.pitch);
        self.fight
            .frame(dt.min(0.05), (width, height), &s, eye, look)
            .map_err(fail)
    }
}
