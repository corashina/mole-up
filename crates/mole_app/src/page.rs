#![expect(unsafe_code, reason = "every WebGL call in glow is unsafe")]

use std::{cell::RefCell, rc::Rc};

use glow::HasContext;
use mole_core::FixedStep;
use wasm_bindgen::prelude::*;
use web_sys::{HtmlCanvasElement, WebGl2RenderingContext, Window};

const STEPS_PER_SECOND: u32 = 60;
const MAX_STEPS_PER_FRAME: u32 = 4;
/// Drawing time grows with the number of pixels. On a sharper screen the browser enlarges the
/// picture, so a 4K monitor costs no more than this.
const MAX_PIXELS: f64 = 1920.0 * 1200.0;

type FrameCallback = Closure<dyn FnMut(f64)>;

struct Page {
    window: Window,
    canvas: HtmlCanvasElement,
    gl: glow::Context,
    clock: FixedStep,
    last_time_ms: Option<f64>,
    steps_run: u64,
}

#[wasm_bindgen(start)]
fn start() -> Result<(), JsValue> {
    // Without this, a crash shows only "unreachable" and a function number.
    std::panic::set_hook(Box::new(|panic| {
        web_sys::console::error_1(&panic.to_string().into());
    }));

    let window = web_sys::window().ok_or("no window")?;
    let canvas: HtmlCanvasElement = window
        .document()
        .and_then(|document| document.get_element_by_id("game"))
        .ok_or("the page has no #game canvas")?
        .dyn_into()?;
    let context: WebGl2RenderingContext = canvas
        .get_context("webgl2")?
        .ok_or("This browser has no WebGL2, which the game needs.")?
        .dyn_into()?;

    let mut page = Page {
        window: window.clone(),
        canvas,
        gl: glow::Context::from_webgl2_context(context),
        clock: FixedStep::new(STEPS_PER_SECOND, MAX_STEPS_PER_FRAME),
        last_time_ms: None,
        steps_run: 0,
    };

    // The callback has to own itself to ask for the next frame, hence the shared cell.
    let callback: Rc<RefCell<Option<FrameCallback>>> = Rc::default();
    let next = Rc::clone(&callback);
    *callback.borrow_mut() = Some(Closure::new(move |time_ms| {
        page.frame(time_ms);
        if let Some(callback) = next.borrow().as_ref() {
            // This fails only when the page is being closed.
            let _ = request_frame(&page.window, callback);
        }
    }));
    if let Some(callback) = callback.borrow().as_ref() {
        request_frame(&window, callback)?;
    }
    Ok(())
}

fn request_frame(window: &Window, callback: &FrameCallback) -> Result<i32, JsValue> {
    window.request_animation_frame(callback.as_ref().unchecked_ref())
}

impl Page {
    fn frame(&mut self, time_ms: f64) {
        let first_frame = self.last_time_ms.is_none();
        let elapsed_ms = time_ms - self.last_time_ms.unwrap_or(time_ms);
        self.last_time_ms = Some(time_ms);

        for _ in 0..self.clock.advance(elapsed_ms / 1000.0) {
            self.steps_run += 1;
        }
        self.fit_canvas();
        self.draw();

        if first_frame {
            // The speed test reads this mark as the load time.
            if let Some(performance) = self.window.performance() {
                let _ = performance.mark("mole:first-frame");
            }
        }
    }

    fn fit_canvas(&self) {
        let width = f64::from(self.canvas.client_width());
        let height = f64::from(self.canvas.client_height());
        let ratio = self
            .window
            .device_pixel_ratio()
            .min((MAX_PIXELS / (width * height).max(1.0)).sqrt());
        let (width, height) = ((width * ratio) as u32, (height * ratio) as u32);
        // Setting the size clears the canvas and reallocates it, so do it only on a change.
        if (self.canvas.width(), self.canvas.height()) != (width, height) {
            self.canvas.set_width(width);
            self.canvas.set_height(height);
        }
    }

    fn draw(&self) {
        // A slow pulse of sky blue, so a frozen loop is visible at a glance.
        let seconds = self.steps_run as f32 / STEPS_PER_SECOND as f32;
        let glow_amount = 0.05 * seconds.sin();
        // SAFETY: the context was made for this canvas and is used only on this thread.
        unsafe {
            self.gl.viewport(
                0,
                0,
                self.canvas.width() as i32,
                self.canvas.height() as i32,
            );
            self.gl
                .clear_color(0.45 + glow_amount, 0.75 + glow_amount, 0.95, 1.0);
            self.gl.clear(glow::COLOR_BUFFER_BIT);
        }
    }
}
