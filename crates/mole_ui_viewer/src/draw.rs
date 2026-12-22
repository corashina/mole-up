//! Draws the stand-in world from above, with the mole in the middle.

use crate::world::{CELL_M, COLUMNS, HALF_PLOT, ROWS, World};
use mole_ui::hud::LIVES;
use std::f64::consts::TAU;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{CanvasRenderingContext2d as Pen, HtmlCanvasElement};

/// Resolution of the soil picture.
const SOIL_PX_PER_M: f64 = 32.0;
/// How much of the plot fits on the shorter side of the window.
const VIEW_M: f64 = 13.0;
const SOILS: [&str; 3] = ["#8a5734", "#c46a3d", "#6e7391"];

pub struct Canvas {
    canvas: HtmlCanvasElement,
    pen: Pen,
    /// Soil and tunnels. Holes are added as they are dug, so it is never redrawn.
    soil: HtmlCanvasElement,
    soil_pen: Pen,
}

impl Canvas {
    pub fn new(canvas: HtmlCanvasElement) -> Result<Self, JsValue> {
        let soil: HtmlCanvasElement = canvas.clone_node()?.dyn_into()?;
        Ok(Self {
            pen: pen(&canvas)?,
            soil_pen: pen(&soil)?,
            canvas,
            soil,
        })
    }

    pub fn draw(&mut self, world: &mut World) -> Result<(), JsValue> {
        self.draw_soil(world)?;
        let (width, height) = (self.canvas.client_width(), self.canvas.client_height());
        // Setting a size wipes the canvas and is slow, so only when it changed.
        if self.canvas.width() != width as u32 || self.canvas.height() != height as u32 {
            self.canvas.set_width(width as u32);
            self.canvas.set_height(height as u32);
        }
        let (width, height) = (f64::from(width), f64::from(height));
        let pen = &self.pen;
        pen.reset_transform()?;
        fill_rect(pen, "#2f7d4f", [0.0, 0.0, width, height]);
        let scale = width.min(height) / VIEW_M;
        let [mole_x, _, mole_z] = world.mole.map(f64::from);
        pen.translate(width / 2.0, height / 2.0)?;
        pen.scale(scale, scale)?;
        pen.translate(-mole_x, -mole_z)?;

        let [w, d] = HALF_PLOT.map(f64::from);
        pen.draw_image_with_html_canvas_element_and_dw_and_dh(
            &self.soil,
            -w,
            -d,
            w * 2.0,
            d * 2.0,
        )?;

        pen.set_line_join("round");
        pen.set_stroke_style_str("#2a2030");
        pen.set_line_width(0.16);
        pen.begin_path();
        for [x, z] in world.outline {
            pen.line_to(x.into(), z.into());
        }
        pen.close_path();
        pen.set_global_alpha(0.3 * f64::from(1.0 - world.collapsed()));
        pen.set_fill_style_str("#3fa39a");
        pen.fill();
        pen.set_global_alpha(1.0);
        pen.stroke();
        for post in &world.posts {
            let standing = post.strain < 1.0;
            let [x, _, z] = post.position.map(f64::from);
            // A post shakes as its soil goes.
            let shake = (mole_x * 90.0 + mole_z * 70.0).sin() * 0.06 * f64::from(post.strain);
            let size = if standing { 0.42 } else { 0.7 };
            pen.set_fill_style_str(if standing { "#cdb994" } else { "#7a3b5d" });
            pen.begin_path();
            pen.rect(x - size + shake, z - size, size * 2.0, size * 2.0);
            pen.fill();
            pen.stroke();
        }

        for charge in world.kit.explosives().map_or(&[][..], |e| e.planted()) {
            let [x, _, z] = charge.position.map(f64::from);
            let lit = (charge.fuse_left_s * 2.0).fract() < 0.5;
            dot(pen, x, z, 0.28, if lit { "#ff4b3a" } else { "#2a2030" })?;
        }
        let [x, _, z] = world.guard.position.map(f64::from);
        dot(pen, x, z, 0.45, "#ff4b3a")?;

        pen.translate(mole_x, mole_z)?;
        pen.rotate(world.heading.into())?;
        dot(pen, -0.3, -0.25, 0.17, "#f29a9b")?;
        dot(pen, 0.3, -0.25, 0.17, "#f29a9b")?;
        let dizzy = world.hits_left < LIVES;
        dot(
            pen,
            0.0,
            0.0,
            0.42,
            if dizzy { "#7a6a96" } else { "#4b3f63" },
        )?;
        dot(pen, 0.0, -0.42, 0.13, "#f29a9b")
    }

    fn draw_soil(&self, world: &mut World) -> Result<(), JsValue> {
        let pen = &self.soil_pen;
        let [w, d] = HALF_PLOT.map(f64::from);
        if world.is_new {
            world.is_new = false;
            self.soil.set_width((w * 2.0 * SOIL_PX_PER_M) as u32);
            self.soil.set_height((d * 2.0 * SOIL_PX_PER_M) as u32);
            pen.scale(SOIL_PX_PER_M, SOIL_PX_PER_M)?;
            pen.translate(w, d)?;
            let cell = f64::from(CELL_M);
            for index in 0..COLUMNS * ROWS {
                let x = (index % COLUMNS) as f32 * CELL_M - HALF_PLOT[0];
                let z = (index / COLUMNS) as f32 * CELL_M - HALF_PLOT[1];
                let soil = usize::from(World::hardness([x, z])) - 1;
                // A hair larger, so no seams show between squares.
                let square = [x.into(), z.into(), cell + 0.02, cell + 0.02];
                fill_rect(pen, SOILS[soil], square);
            }
        }
        for ([x, z], radius) in world.fresh_holes.drain(..) {
            pen.set_fill_style_str("#4a3340");
            pen.begin_path();
            pen.arc(x.into(), z.into(), f64::from(radius) + 0.05, 0.0, TAU)?;
            pen.fill();
        }
        Ok(())
    }
}

fn pen(canvas: &HtmlCanvasElement) -> Result<Pen, JsValue> {
    let pen = canvas.get_context("2d")?.ok_or("no 2d canvas")?;
    Ok(pen.dyn_into()?)
}

fn fill_rect(pen: &Pen, colour: &str, [x, y, w, h]: [f64; 4]) {
    pen.set_fill_style_str(colour);
    pen.fill_rect(x, y, w, h);
}

fn dot(pen: &Pen, x: f64, y: f64, radius: f64, colour: &str) -> Result<(), JsValue> {
    pen.begin_path();
    pen.arc(x, y, radius, 0.0, TAU)?;
    pen.set_fill_style_str(colour);
    pen.fill();
    pen.set_line_width(0.09);
    pen.stroke();
    Ok(())
}
