//! Draws the stand-in garden through the player's eyes: flat shapes, far ones first.

use crate::world::{FRONT, HOUSE_HALF, PILE, Point, SLINGSHOT, WALLS, World};
use std::f64::consts::TAU;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{CanvasRenderingContext2d as Pen, HtmlCanvasElement};

const INK: &str = "#2a2030";
/// Nothing closer to the eye than this is drawn.
const NEAR_M: f32 = 0.2;
/// Height of the picture in units of its distance.
const ZOOM: f64 = 0.8;

pub struct Canvas {
    canvas: HtmlCanvasElement,
    pen: Pen,
}

/// Turns points in the garden into points on the screen.
struct Camera {
    eye: Point,
    yaw: (f32, f32),
    pitch: (f32, f32),
    size: [f64; 2],
}

impl Camera {
    /// Right, up and ahead, seen from the eye.
    fn seen(&self, point: Point) -> Point {
        let [x, y, z] = [0, 1, 2].map(|axis| point[axis] - self.eye[axis]);
        let (sin, cos) = self.yaw;
        let (right, ahead) = (x * cos + z * sin, x * sin - z * cos);
        let (sin, cos) = self.pitch;
        [right, y * cos - ahead * sin, ahead * cos + y * sin]
    }

    fn screen(&self, [right, up, ahead]: Point) -> [f64; 2] {
        let scale = self.size[1] * ZOOM / f64::from(ahead);
        [
            self.size[0] / 2.0 + f64::from(right) * scale,
            self.size[1] / 2.0 - f64::from(up) * scale,
        ]
    }

    /// The corners on the screen, cut off where they pass behind the eye.
    fn outline(&self, corners: &[Point]) -> Vec<[f64; 2]> {
        let mut shown = Vec::new();
        for (index, corner) in corners.iter().enumerate() {
            let here = self.seen(*corner);
            let next = self.seen(corners[(index + 1) % corners.len()]);
            if here[2] > NEAR_M {
                shown.push(self.screen(here));
            }
            if (here[2] > NEAR_M) != (next[2] > NEAR_M) {
                let part = (NEAR_M - here[2]) / (next[2] - here[2]);
                let cut = [0, 1, 2].map(|axis| here[axis] + (next[axis] - here[axis]) * part);
                shown.push(self.screen(cut));
            }
        }
        shown
    }
}

impl Canvas {
    pub fn new(canvas: HtmlCanvasElement) -> Result<Self, JsValue> {
        let pen = canvas.get_context("2d")?.ok_or("no 2d canvas")?;
        let pen: Pen = pen.dyn_into()?;
        Ok(Self { canvas, pen })
    }

    pub fn draw(&self, world: &World) -> Result<(), JsValue> {
        let (width, height) = (self.canvas.client_width(), self.canvas.client_height());
        // Setting a size is slow, so only when it changed.
        if self.canvas.width() != width as u32 || self.canvas.height() != height as u32 {
            self.canvas.set_width(width as u32);
            self.canvas.set_height(height as u32);
        }
        let size = [f64::from(width), f64::from(height)];
        let camera = Camera {
            eye: world.eye(),
            yaw: world.yaw.sin_cos(),
            pitch: world.pitch.sin_cos(),
            size,
        };
        let pen = &self.pen;
        pen.set_line_join("round");
        pen.set_fill_style_str("#79c3d6");
        pen.fill_rect(0.0, 0.0, size[0], size[1]);
        let horizon = size[1] / 2.0 + f64::from(world.pitch.tan()) * size[1] * ZOOM;
        pen.set_fill_style_str("#6db544");
        pen.fill_rect(0.0, horizon, size[0], (size[1] - horizon).max(0.0));

        self.house(&camera, -FRONT, "#e5b98a", &world.their_holes)?;
        if let Some((_, [x, _, z])) = world.plane {
            // The shadow of what is about to fall.
            let spot = [[-1.0, -0.6], [1.0, -0.6], [1.0, 0.6], [-1.0, 0.6]];
            let spot = spot.map(|[right, back]| [x + right, 0.02, z.max(-FRONT + 0.8) + back]);
            self.shape(&camera, &spot, "#2f7d4f", 2.0);
        }
        for post in -16..16 {
            let x = post as f32 * 0.6;
            self.board(&camera, [x, 0.0, 0.0], [0.42, 1.2], "#fbefd5");
        }
        self.board(&camera, SLINGSHOT, [1.6, 0.6], "#c98b4e");
        self.board(&camera, SLINGSHOT, [0.25, 1.7], "#c98b4e");
        self.board(&camera, PILE, [1.8, 0.5], "#c98b4e");
        self.house(&camera, FRONT, "#b9cf9b", &world.your_holes)?;
        for stone in &world.stones {
            let radius = if stone.large { 0.4 } else { 0.15 };
            self.dot(&camera, stone.at, radius, "#cdb994")?;
        }
        Ok(())
    }

    fn house(
        &self,
        camera: &Camera,
        z: f32,
        walls: &str,
        holes: &[(Point, f32)],
    ) -> Result<(), JsValue> {
        let wall = |[left, right]: [f32; 2], [low, high]: [f32; 2]| {
            [
                [left, low, z],
                [right, low, z],
                [right, high, z],
                [left, high, z],
            ]
        };
        let w = HOUSE_HALF;
        self.shape(camera, &wall([-w, w], [0.0, WALLS]), walls, 4.0);
        let roof = [
            [-w - 0.5, WALLS, z],
            [w + 0.5, WALLS, z],
            [0.0, WALLS + 2.6, z],
        ];
        self.shape(camera, &roof, "#ff6b4f", 4.0);
        self.shape(camera, &wall([-0.6, 0.6], [0.0, 2.1]), "#7b4a2c", 3.0);
        for x in [-3.2, 3.2] {
            for y in [1.0, 3.3] {
                let window = wall([x - 0.7, x + 0.7], [y, y + 1.1]);
                self.shape(camera, &window, "#2f9fe0", 3.0);
            }
        }
        for ([x, y, _], radius) in holes {
            self.dot(camera, [*x, y.max(0.8), z], *radius, "#4a3340")?;
        }
        Ok(())
    }

    /// A flat board that stands on the lawn.
    fn board(&self, camera: &Camera, [x, y, z]: Point, [width, height]: [f32; 2], colour: &str) {
        let half = width / 2.0;
        let corners = [
            [x - half, y, z],
            [x + half, y, z],
            [x + half, y + height, z],
            [x - half, y + height, z],
        ];
        self.shape(camera, &corners, colour, 2.0);
    }

    fn shape(&self, camera: &Camera, corners: &[Point], colour: &str, line: f64) {
        let pen = &self.pen;
        pen.begin_path();
        for [x, y] in camera.outline(corners) {
            pen.line_to(x, y);
        }
        pen.close_path();
        self.paint(colour, line);
    }

    fn dot(&self, camera: &Camera, at: Point, radius: f32, colour: &str) -> Result<(), JsValue> {
        let seen = camera.seen(at);
        if seen[2] < NEAR_M {
            return Ok(());
        }
        let [x, y] = camera.screen(seen);
        let radius = f64::from(radius / seen[2]) * camera.size[1] * ZOOM;
        self.pen.begin_path();
        self.pen.arc(x, y, radius, 0.0, TAU)?;
        self.paint(colour, 2.0);
        Ok(())
    }

    fn paint(&self, colour: &str, line: f64) {
        self.pen.set_fill_style_str(colour);
        self.pen.fill();
        self.pen.set_stroke_style_str(INK);
        self.pen.set_line_width(line);
        self.pen.stroke();
    }
}
