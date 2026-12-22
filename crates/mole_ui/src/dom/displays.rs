//! The sonar screen and the map: the two things drawn on a canvas.

use super::build::{add, add_html, add_text};
use super::pictures::{self, Icon};
use crate::hud::HudView;
use crate::text::{self, heading};
use mole_gear::geometry::{Position, bearing};
use mole_gear::map::{CELL_M, Mark, TunnelMap};
use mole_gear::sonar::{EchoKind, Sonar};
use std::f64::consts::TAU;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{CanvasRenderingContext2d as Pen, Element, HtmlCanvasElement, HtmlElement};

type Drawn = Result<(), JsValue>;

/// Tunnels closer to the lawn than this count as shallow.
const SHALLOW_M: f32 = 1.5;
/// Longest side of the cached tunnel drawing, in pixels.
const TUNNELS_PX: usize = 1024;

/// Colours for canvases, read from the stylesheet so they are only set there.
pub(super) struct Palette {
    ink: String,
    paper: String,
    accent: String,
    water: String,
    yellow: String,
    stone: String,
    shallow: String,
    deep: String,
}

impl Palette {
    pub fn read(root: &Element) -> Result<Self, JsValue> {
        let style = web_sys::window()
            .and_then(|window| window.get_computed_style(root).ok().flatten())
            .ok_or_else(|| JsValue::from_str("no styles"))?;
        let colour = |name| -> Result<String, JsValue> {
            Ok(style.get_property_value(name)?.trim().to_owned())
        };
        Ok(Self {
            ink: colour("--ink")?,
            paper: colour("--paper")?,
            accent: colour("--accent")?,
            water: colour("--water")?,
            yellow: colour("--yellow")?,
            stone: colour("--stone")?,
            shallow: colour("--soil-light")?,
            deep: colour("--soil-dark")?,
        })
    }
}

/// The round sonar screen. The mole is in the middle, looking up.
pub(super) struct SonarDial {
    root: HtmlElement,
    canvas: HtmlCanvasElement,
    pen: Pen,
    legend: [Element; 4],
    found: [bool; 4],
    visible: bool,
}

const ECHO_KINDS: [EchoKind; 4] = [
    EchoKind::Foundation,
    EchoKind::Pipe,
    EchoKind::Cable,
    EchoKind::Guard,
];
/// Outlines of the echoes, 10 by 10 around their middle.
const ECHO_SHAPES: [&[[f64; 2]]; 4] = [
    &[[-4.5, -4.0], [4.0, -4.5], [4.5, 4.0], [-4.0, 4.5]],
    &[[-6.5, -2.2], [6.5, -2.6], [6.5, 2.2], [-6.5, 2.6]],
    &[
        [1.5, -6.5],
        [-4.5, 1.0],
        [-0.5, 1.0],
        [-1.5, 6.5],
        [4.5, -1.5],
        [0.5, -1.5],
    ],
    &[[0.0, -6.0], [6.0, 5.0], [-6.0, 5.0]],
];
const ECHO_ICONS: [Icon; 4] = [
    &[("stone", "M8 9 39 6l3 33-32 3z")],
    &[("water", "M1 17 47 15v16L1 33z")],
    &[("y", "M29 1 9 27h13l-4 20 21-28H26z")],
    &[("a", "M24 3 46 43H2z")],
];

impl SonarDial {
    pub fn new(parent: &Element) -> Result<Self, JsValue> {
        let root = add_html(parent, "div", "sonar")?;
        root.set_hidden(true);
        let (canvas, pen) = canvas(&root)?;
        let list = add(&root, "p", "legend")?;
        let entry = |index: usize| -> Result<Element, JsValue> {
            let entry = add(&list, "span", "")?;
            pictures::icon(&entry, "icon", ECHO_ICONS[index])?;
            add_text(&entry, "b", "", text::echo(ECHO_KINDS[index]))?;
            entry.set_attribute("hidden", "")?;
            Ok(entry)
        };
        Ok(Self {
            legend: [entry(0)?, entry(1)?, entry(2)?, entry(3)?],
            root,
            canvas,
            pen,
            found: [false; 4],
            visible: false,
        })
    }

    /// Draws, but only while there is a wave or an echo to see.
    pub fn update(&mut self, view: &HudView<'_>, palette: &Palette) -> Drawn {
        let sonar = view
            .kit
            .sonar()
            .filter(|sonar| sonar.wave().is_some() || !sonar.echoes().is_empty());
        if sonar.is_some() != self.visible {
            self.visible = sonar.is_some();
            self.root.set_hidden(!self.visible);
            if self.visible {
                fit(&self.canvas);
            }
        }
        let Some(sonar) = sonar else { return Ok(()) };
        self.show_legend(sonar)?;
        self.draw(sonar, view.mole, view.heading, palette)
    }

    pub fn resized(&self) {
        if self.visible {
            fit(&self.canvas);
        }
    }

    fn show_legend(&mut self, sonar: &Sonar) -> Drawn {
        let echoes = sonar.echoes();
        let found = ECHO_KINDS.map(|kind| echoes.iter().any(|echo| echo.kind == kind));
        for ((entry, now), before) in self.legend.iter().zip(found).zip(self.found) {
            if now != before {
                entry.toggle_attribute_with_force("hidden", !now)?;
            }
        }
        self.found = found;
        Ok(())
    }

    fn draw(&self, sonar: &Sonar, mole: Position, heading: f32, palette: &Palette) -> Drawn {
        let pen = &self.pen;
        // Everything below is drawn on a 200 by 200 sheet around the mole.
        let unit = f64::from(self.canvas.width()) / 200.0;
        pen.set_transform(unit, 0.0, 0.0, unit, 100.0 * unit, 100.0 * unit)?;
        pen.clear_rect(-100.0, -100.0, 200.0, 200.0);
        let metre = 90.0 / f64::from(sonar.level().range_m);
        let place = |target: Position| {
            let angle = f64::from(bearing(mole, heading, target));
            let away = f64::from((target[0] - mole[0]).hypot(target[2] - mole[2])) * metre;
            (angle.sin() * away, -angle.cos() * away, away)
        };

        circle(pen, 0.0, 0.0, 96.0)?;
        fill(pen, &palette.deep);
        pen.save();
        pen.clip();
        outline(pen, &palette.shallow, 1.5);
        for ring in [30.0, 60.0, 90.0] {
            circle(pen, 0.0, 0.0, ring)?;
            pen.stroke();
        }
        if let Some(wave) = sonar.wave() {
            let (x, y, _) = place(wave.origin);
            let radius = f64::from(wave.radius_m) * metre;
            circle(pen, x, y, radius)?;
            outline(pen, &palette.paper, 5.0);
            pen.stroke();
            circle(pen, x, y, (radius - 9.0).max(0.0))?;
            pen.set_line_width(2.0);
            pen.stroke();
        }
        for echo in sonar.echoes() {
            let (x, y, away) = place(echo.position);
            if away > 100.0 {
                continue;
            }
            let kind = ECHO_KINDS.iter().position(|&k| k == echo.kind);
            let kind = kind.unwrap_or_default();
            let colour = [
                &palette.stone,
                &palette.water,
                &palette.yellow,
                &palette.accent,
            ][kind];
            pen.set_global_alpha(0.15 + 0.85 * f64::from(echo.strength()));
            // A fresh echo pops, then settles.
            let size = 1.3 + 0.9 * f64::from(1.0 - echo.age_s / 0.25).max(0.0);
            polygon(pen, ECHO_SHAPES[kind], x, y, size);
            outline(pen, &palette.ink, 3.0);
            pen.stroke();
            fill(pen, colour);
        }
        pen.set_global_alpha(1.0);
        pen.restore();
        polygon(
            pen,
            &[[0.0, -8.0], [6.0, 7.0], [0.0, 4.0], [-6.0, 7.0]],
            0.0,
            0.0,
            1.0,
        );
        outline(pen, &palette.ink, 4.0);
        pen.stroke();
        fill(pen, &palette.paper);
        circle(pen, 0.0, 0.0, 96.0)?;
        outline(pen, &palette.ink, 7.0);
        pen.stroke();
        Ok(())
    }
}

/// The map, north up.
pub(super) struct MapSheet {
    root: HtmlElement,
    canvas: HtmlCanvasElement,
    pen: Pen,
    /// The tunnels alone, redrawn only when the mole has dug somewhere new.
    tunnels: HtmlCanvasElement,
    tunnels_pen: Pen,
    tunnels_revision: Option<u32>,
    /// What is on the sheet now.
    pose: Option<[i32; 3]>,
    marks: Vec<Mark>,
    pub open: bool,
}

impl MapSheet {
    pub fn new(parent: &Element) -> Result<Self, JsValue> {
        let root = add_html(parent, "div", "map")?;
        root.set_hidden(true);
        add_text(&root, "h2", "", heading::MAP)?;
        let (sheet, pen) = canvas(&root)?;
        let legend = add(&root, "p", "legend")?;
        for (icon, label) in [
            (pictures::PAW, heading::YOU),
            (
                &[("a", "M24 4a20 20 0 1 0 .1 0z")] as Icon,
                heading::WEAK_POINT,
            ),
            (&[("light", "M4 16h40v16H4z")], heading::SHALLOW),
            (&[("s", "M4 16h40v16H4z")], heading::DEEP),
        ] {
            let entry = add(&legend, "span", "")?;
            pictures::icon(&entry, "icon", icon)?;
            add_text(&entry, "b", "", label)?;
        }
        let holder = add(&root, "div", "")?;
        let (tunnels, tunnels_pen) = canvas(&holder)?;
        holder.remove();
        Ok(Self {
            root,
            canvas: sheet,
            pen,
            tunnels,
            tunnels_pen,
            tunnels_revision: None,
            pose: None,
            marks: Vec::new(),
            open: false,
        })
    }

    /// Opens or closes the map.
    pub fn set_open(&mut self, open: bool) {
        self.open = open;
        self.resized();
        self.root.set_hidden(!open);
    }

    /// Draws again at the new size on the next update.
    pub fn resized(&mut self) {
        self.pose = None;
    }

    /// The next house starts with a clean sheet.
    pub fn forget_tunnels(&mut self) {
        self.tunnels_revision = None;
    }

    /// Redraws the open map if the mole, a mark or a tunnel visibly changed.
    pub fn update(&mut self, view: &HudView<'_>, palette: &Palette) -> Drawn {
        let Some(map) = view.kit.map().filter(|_| self.open) else {
            return Ok(());
        };
        let new_tunnels = self.tunnels_revision != Some(map.revision());
        if new_tunnels {
            self.tunnels_revision = Some(map.revision());
            self.draw_tunnels(map, palette)?;
        }
        let pose = [
            (view.mole[0] * 10.0) as i32,
            (view.mole[2] * 10.0) as i32,
            (view.heading.to_degrees() / 3.0) as i32,
        ];
        if !new_tunnels && self.pose == Some(pose) && same_marks(&self.marks, map.marks()) {
            return Ok(());
        }
        if self.pose.is_none() {
            let (columns, rows) = map.size();
            let shape = format!("{columns} / {rows}");
            self.canvas.style().set_property("aspect-ratio", &shape)?;
            fit(&self.canvas);
        }
        self.pose = Some(pose);
        self.marks.clear();
        self.marks.extend_from_slice(map.marks());
        self.draw(map, view, palette)
    }

    fn draw_tunnels(&self, map: &TunnelMap, palette: &Palette) -> Drawn {
        let (columns, rows) = map.size();
        let cell = (TUNNELS_PX / columns.max(rows)).clamp(2, 16);
        // Setting the size also wipes the canvas.
        self.tunnels.set_width((columns * cell) as u32);
        self.tunnels.set_height((rows * cell) as u32);
        let pen = &self.tunnels_pen;
        let cell = cell as f64;
        let blobs = |radius: f64, wanted: fn(f32) -> bool, colour: &str| -> Drawn {
            pen.begin_path();
            for row in 0..rows {
                for column in 0..columns {
                    if !map.depth_m(column, row).is_some_and(wanted) {
                        continue;
                    }
                    let (x, y) = ((column as f64 + 0.5) * cell, (row as f64 + 0.5) * cell);
                    pen.move_to(x + radius * cell, y);
                    pen.arc(x, y, radius * cell, 0.0, TAU)?;
                }
            }
            fill(pen, colour);
            Ok(())
        };
        blobs(1.05, |_| true, &palette.ink)?;
        blobs(0.75, |depth| depth >= SHALLOW_M, &palette.deep)?;
        blobs(0.75, |depth| depth < SHALLOW_M, &palette.shallow)
    }

    fn draw(&self, map: &TunnelMap, view: &HudView<'_>, palette: &Palette) -> Drawn {
        let pen = &self.pen;
        let (width, height) = (
            f64::from(self.canvas.width()),
            f64::from(self.canvas.height()),
        );
        pen.set_transform(1.0, 0.0, 0.0, 1.0, 0.0, 0.0)?;
        pen.clear_rect(0.0, 0.0, width, height);
        let metre = width / (map.size().0 as f64 * f64::from(CELL_M));
        let min = map.plot().min;
        let place = |x: f32, z: f32| (f64::from(x - min[0]) * metre, f64::from(z - min[1]) * metre);
        // Line widths and symbols keep their size on screen, whatever the plot.
        let unit = width.min(height) / 200.0;

        pen.draw_image_with_html_canvas_element_and_dw_and_dh(
            &self.tunnels,
            0.0,
            0.0,
            width,
            height,
        )?;
        pen.begin_path();
        for &[x, z] in view.house_outline {
            let (x, y) = place(x, z);
            pen.line_to(x, y);
        }
        pen.close_path();
        outline(pen, &palette.paper, 5.0 * unit);
        pen.stroke();
        outline(pen, &palette.ink, 2.5 * unit);
        pen.stroke();

        for mark in map.marks() {
            let (x, y) = place(mark.position[0], mark.position[2]);
            circle(pen, x, y, 7.0 * unit)?;
            outline(pen, &palette.ink, 4.0 * unit);
            pen.stroke();
            fill(pen, &palette.paper);
            // A dot in the middle, so that an untouched point isn't an empty ring.
            circle(pen, x, y, 2.4 * unit)?;
            fill(pen, &palette.accent);
            let share = mark.strain.map_or(1.0, f64::from);
            let start = -TAU / 4.0;
            pen.begin_path();
            pen.move_to(x, y);
            pen.arc(x, y, 6.0 * unit, start, start + TAU * share)?;
            fill(pen, &palette.accent);
        }

        let (x, y) = place(view.mole[0], view.mole[2]);
        pen.translate(x, y)?;
        pen.rotate(f64::from(view.heading))?;
        let arrow = [[0.0, -11.0], [8.0, 9.0], [0.0, 5.0], [-8.0, 9.0]];
        polygon(pen, &arrow, 0.0, 0.0, unit);
        outline(pen, &palette.ink, 5.0 * unit);
        pen.stroke();
        fill(pen, &palette.yellow);
        Ok(())
    }
}

/// Strain only counts as changed when the drawn slice would visibly grow.
fn same_marks(shown: &[Mark], now: &[Mark]) -> bool {
    let slice = |mark: &Mark| (mark.id, mark.strain.map(|strain| (strain * 32.0) as u8));
    shown.iter().map(slice).eq(now.iter().map(slice))
}

fn canvas(parent: &Element) -> Result<(HtmlCanvasElement, Pen), JsValue> {
    let canvas = add(parent, "canvas", "")?.dyn_into::<HtmlCanvasElement>()?;
    let pen = canvas
        .get_context("2d")?
        .ok_or_else(|| JsValue::from_str("no 2d canvas"))?
        .dyn_into::<Pen>()?;
    pen.set_line_join("round");
    Ok((canvas, pen))
}

/// Gives a canvas as many pixels as it covers on screen.
fn fit(canvas: &HtmlCanvasElement) {
    let density = web_sys::window().map_or(1.0, |window| window.device_pixel_ratio());
    // Beyond 2 nobody sees the difference, but every pixel still costs.
    let density = density.clamp(1.0, 2.0);
    canvas.set_width((f64::from(canvas.client_width()) * density) as u32);
    canvas.set_height((f64::from(canvas.client_height()) * density) as u32);
}

fn circle(pen: &Pen, x: f64, y: f64, radius: f64) -> Drawn {
    pen.begin_path();
    pen.arc(x, y, radius, 0.0, TAU)
}

fn polygon(pen: &Pen, corners: &[[f64; 2]], x: f64, y: f64, scale: f64) {
    pen.begin_path();
    for [dx, dy] in corners {
        pen.line_to(x + dx * scale, y + dy * scale);
    }
    pen.close_path();
}

fn fill(pen: &Pen, colour: &str) {
    pen.set_fill_style_str(colour);
    pen.fill();
}

fn outline(pen: &Pen, colour: &str, width: f64) {
    pen.set_stroke_style_str(colour);
    pen.set_line_width(width);
}
