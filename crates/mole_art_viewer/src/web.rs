//! The functions the viewer page calls.

use crate::gl::{Camera, Draw, Model, Renderer};
use crate::play::Play;
use crate::scenes::{self, Scene};
use glam::camera::rh::view;
use glam::{Mat4, Quat, Vec3};
use mole_art::characters::{Action, Kind};
use mole_art::effects::{Burst, Effects};
use mole_art::palette;
use mole_art::shader::MAX_JOINTS;
use wasm_bindgen::prelude::*;
use web_sys::{HtmlCanvasElement, WebGl2RenderingContext, WebGlContextAttributes};

#[wasm_bindgen]
pub struct Viewer {
    context: WebGl2RenderingContext,
    /// Set while the level is on the screen instead of a scene.
    play: Option<Play>,
    r: Renderer,
    scene: Scene,
    fixed: Model,
    loose: Vec<Model>,
    landed: Vec<bool>,
    actors: Vec<Model>,
    gadgets: Vec<Model>,
    fx: Effects,
    clock: f32,
    fall: Option<f32>,
    action: Option<Action>,
    /// When it was chosen, on `clock`.
    acted: f32,
    yaw: f32,
    pitch: f32,
    dist: f32,
    /// Triangles and vertices in the scene.
    size: (usize, usize),
}

fn fail(e: impl std::fmt::Debug) -> JsError {
    JsError::new(&format!("{e:?}"))
}

#[wasm_bindgen]
impl Viewer {
    #[wasm_bindgen(constructor)]
    pub fn new(canvas: &HtmlCanvasElement) -> Result<Viewer, JsError> {
        let a = WebGlContextAttributes::new();
        a.set_antialias(true);
        a.set_alpha(false);
        let ctx = canvas
            .get_context_with_context_options("webgl2", &a)
            .map_err(fail)?
            .ok_or_else(|| JsError::new("This browser has no WebGL2"))?
            .dyn_into::<WebGl2RenderingContext>()
            .map_err(fail)?;
        let r = Renderer::new(glow::Context::from_webgl2_context(ctx.clone())).map_err(fail)?;
        let scene = scenes::build("cottage");
        let fixed = r.upload(&scene.fixed).map_err(fail)?;
        let mut v = Viewer {
            context: ctx,
            play: None,
            r,
            scene,
            fixed,
            loose: vec![],
            landed: vec![],
            actors: vec![],
            gadgets: vec![],
            fx: Effects::default(),
            clock: 0.0,
            fall: None,
            action: None,
            acted: 0.0,
            yaw: 0.0,
            pitch: 0.0,
            dist: 1.0,
            size: (0, 0),
        };
        v.fill()?;
        Ok(v)
    }

    pub fn show(&mut self, name: &str) -> Result<(), JsError> {
        if let Some(number) = name.strip_prefix("level") {
            let number = number.parse::<usize>().map_or(0, |n| n.clamp(1, 10) - 1);
            let gl = glow::Context::from_webgl2_context(self.context.clone());
            let play = Play::new(gl, number).map_err(fail)?;
            self.scene.camera = (Vec3::new(0.0, 1.2, 0.0), 0.5, 0.12, play.distance);
            self.scene.inside = false;
            (self.yaw, self.pitch, self.dist) = (0.5, 0.12, play.distance);
            self.play = Some(play);
            return Ok(());
        }
        self.play = None;
        self.scene = scenes::build(name);
        self.r.free(&self.fixed);
        let old = self.loose.drain(..).chain(self.actors.drain(..));
        for m in old.chain(self.gadgets.drain(..)) {
            self.r.free(&m);
        }
        self.fixed = self.r.upload(&self.scene.fixed).map_err(fail)?;
        self.fill()
    }

    fn fill(&mut self) -> Result<(), JsError> {
        let s = &self.scene;
        let up = |m| self.r.upload(m).map_err(fail);
        self.loose = s.batches.iter().map(up).collect::<Result<_, _>>()?;
        self.actors = s
            .actors
            .iter()
            .map(|a| up(&a.character.mesh))
            .collect::<Result<_, _>>()?;
        self.gadgets = s
            .gadgets
            .iter()
            .map(|g| up(&g.mesh))
            .collect::<Result<_, _>>()?;
        self.landed = vec![false; s.loose.len()];
        (self.yaw, self.pitch, self.dist) = (s.camera.1, s.camera.2, s.camera.3);
        (self.clock, self.fall, self.action) = (0.0, None, None);
        self.fx = Effects::default();
        let all = || {
            std::iter::once(&s.fixed)
                .chain(s.batches.iter())
                .chain(s.actors.iter().map(|a| &a.character.mesh))
                .chain(s.gadgets.iter().map(|g| &g.mesh))
        };
        self.size = (
            all().map(|m| m.triangle_count()).sum(),
            all().map(|m| m.vertices.len()).sum(),
        );
        Ok(())
    }

    pub fn turn(&mut self, dx: f32, dy: f32) {
        self.yaw -= dx;
        let (lo, hi) = if self.scene.inside {
            (-0.9, 0.9)
        } else {
            (0.02, 1.4)
        };
        self.pitch = (self.pitch + if self.scene.inside { -dy } else { dy }).clamp(lo, hi);
    }

    pub fn zoom(&mut self, k: f32) {
        self.dist = (self.dist * k).clamp(self.scene.camera.3 * 0.25, self.scene.camera.3 * 1.8);
    }

    /// Aims the camera at a point, for close-up checks.
    pub fn look(&mut self, x: f32, y: f32, z: f32, yaw: f32, pitch: f32, dist: f32) {
        self.scene.camera.0 = Vec3::new(x, y, z);
        (self.yaw, self.pitch, self.dist) = (yaw, pitch, dist);
    }

    /// Makes every character do one thing: idle, walk, alert, work or panic.
    pub fn act(&mut self, name: &str) {
        self.acted = self.clock;
        self.action = match name {
            "idle" => Some(Action::Idle),
            "walk" => Some(Action::Walk),
            "alert" => Some(Action::Alert),
            "work" => Some(Action::Work),
            "panic" => Some(Action::Panic),
            "windup" => Some(Action::WindUp),
            "strike" => Some(Action::Strike),
            "point" => Some(Action::Point),
            "dazed" => Some(Action::Dazed),
            _ => None,
        };
        if let Some(play) = &mut self.play {
            play.tricks = name == "tricks";
            play.act(self.action);
        }
    }

    /// Drops the house apart, or puts it back. A canned fall, not real physics.
    pub fn collapse(&mut self) {
        if let Some(play) = &mut self.play {
            if play.undermine {
                let name = play.name.clone();
                if let Err(e) = self.show(&name) {
                    web_sys::console::error_1(&e.into());
                }
            } else {
                play.undermine = true;
            }
            return;
        }
        self.fall = if self.fall.is_none() {
            Some(self.clock)
        } else {
            None
        };
        self.landed.fill(false);
    }

    pub fn can_collapse(&self) -> bool {
        self.play.is_some() || !self.scene.loose.is_empty()
    }

    /// Triangles, vertices, draw calls last frame.
    pub fn stats(&self) -> Vec<u32> {
        if let Some(play) = &self.play {
            let stats = play.stats();
            return vec![stats.triangles, 0, stats.draws];
        }
        vec![self.size.0 as u32, self.size.1 as u32, self.r.draws]
    }

    pub fn frame(&mut self, dt: f32, width: i32, height: i32) {
        let dt = dt.min(0.05);
        if let Some(play) = &mut self.play {
            let (sy, cy) = self.yaw.sin_cos();
            let (sp, cp) = self.pitch.sin_cos();
            let eye = self.scene.camera.0 + Vec3::new(sy * cp, sp, cy * cp) * self.dist;
            let size = (width as u32, height as u32);
            if let Err(e) = play.frame(dt, size, eye, -self.yaw, -self.pitch) {
                web_sys::console::error_1(&e.into());
            }
            return;
        }
        self.clock += dt;
        let t = self.clock;
        let s = &self.scene;
        for e in &s.emitters {
            if (t / e.every).floor() != ((t - dt) / e.every).floor() && self.fall.is_none() {
                self.fx.burst(e.burst, e.pos, e.dir);
            }
        }
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let target = s.camera.0;
        let cam = if s.inside {
            Camera {
                eye: target,
                forward: Vec3::new(-sy * cp, sp, -cy * cp),
                fov: 1.2,
            }
        } else {
            let back = Vec3::new(sy * cp, sp, cy * cp);
            // Narrow screens need more distance to fit the same width.
            let fit = (1.25 * height as f32 / width.max(1) as f32).max(1.0);
            Camera {
                eye: target + back * self.dist * fit,
                forward: -back,
                fov: 0.75,
            }
        };
        let mut items = vec![Draw {
            model: &self.fixed,
            joints: [Mat4::IDENTITY; MAX_JOINTS],
            near: false,
        }];
        let mut poses = vec![[Mat4::IDENTITY; MAX_JOINTS]; s.batches.len()];
        for (i, l) in s.loose.iter().enumerate() {
            let m = match self.fall.map(|f| t - f - l.delay) {
                Some(u) if u > 0.0 => {
                    let rest = 0.15 + 0.25 * ((i * 29) % 7) as f32 / 7.0;
                    let y = l.center.y - 4.9 * u * u;
                    if y <= rest && !self.landed[i] {
                        self.landed[i] = true;
                        let k = l.size * 0.12;
                        if i % 3 == 0 {
                            self.fx
                                .burst(Burst::Crash(k), l.center.with_y(0.3), Vec3::Y);
                        }
                    }
                    let hit = ((l.center.y - rest).max(0.0) / 4.9).sqrt();
                    let k = u.min(hit);
                    let spin = Vec3::new((i as f32 * 1.7).sin(), 0.3, (i as f32 * 2.3).cos());
                    let out = l.center.with_y(0.0) * 0.16 * k;
                    Mat4::from_translation(l.center.with_y(y.max(rest)) + out)
                        * Mat4::from_quat(Quat::from_scaled_axis(spin * k * 0.8))
                        * Mat4::from_translation(-l.center)
                }
                _ => Mat4::IDENTITY,
            };
            poses[i / MAX_JOINTS][i % MAX_JOINTS] = m;
        }
        for (model, joints) in self.loose.iter().zip(poses) {
            items.push(Draw {
                model,
                joints,
                near: false,
            });
        }
        for (a, m) in s.actors.iter().zip(&self.actors) {
            let near = a.character.kind == Kind::MolePaws;
            let place = if near {
                view::look_to_mat4(cam.eye, cam.forward, Vec3::Y).inverse()
            } else {
                a.place
            };
            let (action, t) = match self.action {
                Some(action) => scenes::show_off(action, t - self.acted),
                None => (a.action, t + a.offset),
            };
            let joints = a.character.pose(action, t, place);
            items.push(Draw {
                model: m,
                joints,
                near,
            });
        }
        for (g, model) in s.gadgets.iter().zip(&self.gadgets) {
            let eye = view::look_to_mat4(cam.eye, cam.forward, Vec3::Y).inverse();
            items.push(Draw {
                model,
                joints: (g.pose)(t, eye),
                near: g.near,
            });
        }
        self.fx.update(dt);
        let sonar = s.sonar.map_or([0.0, -999.0, 0.0, 0.0], |p| {
            [p.x, p.y, p.z, (t % 3.5) * 5.0]
        });
        let glow = if s.sonar.is_some() {
            (1.0 - (t % 3.5) / 2.2).max(0.0) * 1.4
        } else {
            0.0
        };
        let sonar_color = palette::SONAR.linear().map(|c| c * glow);
        (self.r.draws, self.r.triangles) = (0, 0);
        let shadow = if s.inside {
            Mat4::from_translation(Vec3::splat(9.0))
        } else {
            self.r.shadows(&s.mood, target, s.camera.3 * 0.85, &items)
        };
        let sprites = self.fx.sprites(cam.eye);
        self.r.draw(
            (width, height),
            &cam,
            &s.mood,
            shadow,
            sonar,
            sonar_color,
            !s.inside,
            &items,
            sprites,
        );
    }
}
