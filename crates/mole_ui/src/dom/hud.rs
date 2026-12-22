//! The HUD. Elements are made once; afterwards only values that changed on
//! screen are written.

use super::build::{add, add_html, add_shape, add_svg, add_text, kick};
use super::displays::{MapSheet, Palette, SonarDial};
use super::pictures;
use crate::controls::{Controls, GameAction};
use crate::hud::{
    AlertStage, COOLDOWN_STEPS, HudValues, HudView, LIVES, MAX_TREMOR_MARKS, TREMOR_STEPS,
    TremorMark,
};
use crate::text::{self, KeyLayout, heading};
use wasm_bindgen::JsValue;
use web_sys::{Element, HtmlElement};

type Drawn = Result<(), JsValue>;

/// How far from the middle of the screen a footstep shows, in vw and vh. Wide
/// enough to leave the view clear, and an ellipse stays out of the corners.
const TREMOR_ELLIPSE: (f64, f64) = (41.0, 33.0);

pub(super) struct Hud {
    pub root: HtmlElement,
    palette: Palette,
    shown: Option<HudValues>,
    alert: Element,
    stage: Element,
    alert_fill: HtmlElement,
    house: Element,
    standing: HtmlElement,
    collapsed: Element,
    strain: Element,
    notch: HtmlElement,
    lives: Element,
    paws: Vec<Element>,
    depth: Element,
    sonar_slot: Slot,
    map_slot: Slot,
    charge_slot: Slot,
    hint: HtmlElement,
    shiver: HtmlElement,
    tremors: Vec<Tremor>,
    ouch: Element,
    sonar: SonarDial,
    map: MapSheet,
}

struct Slot {
    root: HtmlElement,
    key: Element,
    cover: HtmlElement,
    count: Element,
}

struct Tremor {
    root: HtmlElement,
    who: HtmlElement,
    name: Element,
    boot: Element,
    dog: Element,
}

impl Hud {
    pub fn new(parent: &Element) -> Result<Self, JsValue> {
        let root = add_html(parent, "div", "hud")?;
        root.set_hidden(true);
        let ouch = add(&root, "div", "ouch")?;

        let alert = add(&root, "div", "corner alert")?;
        for stage in [
            AlertStage::Calm,
            AlertStage::Curious,
            AlertStage::Alert,
            AlertStage::Hunting,
        ] {
            let face = pictures::face(&alert, stage)?;
            face.set_attribute("data-face", stage_name(stage))?;
        }
        let words = add(&alert, "div", "")?;
        let stage = add(&words, "b", "")?;
        let bar = add(&words, "div", "bar")?;
        let alert_fill = add_html(&bar, "i", "")?;

        let house = add(&root, "div", "corner house-meter")?;
        let (standing, notch) = house_meter(&house)?;
        let words = add(&house, "div", "")?;
        let collapsed = add(&words, "b", "")?;
        let strain = add(&words, "span", "")?;

        let body = add(&root, "div", "corner body")?;
        let lives = add(&body, "div", "lives")?;
        lives.set_attribute("role", "img")?;
        let paws = (0..LIVES)
            .map(|_| pictures::icon(&lives, "icon", pictures::PAW))
            .collect::<Result<_, _>>()?;
        let depth = add(&body, "span", "")?;

        let tools = add(&root, "div", "corner tools")?;
        let sonar_slot = Slot::new(&tools, pictures::SONAR)?;
        let map_slot = Slot::new(&tools, pictures::MAP)?;
        let charge_slot = Slot::new(&tools, pictures::BOMB)?;

        let hint = add_html(&root, "p", "hint")?;
        hint.set_attribute("role", "status")?;

        let shiver = add_html(&root, "div", "shiver")?;
        let waves = add_svg(&shiver, "waves", "0 0 200 40")?;
        for path in [
            "M10 28c12-20 24-20 36 0s24 20 36 0 24-20 36 0 24 20 36 0 24-20 36 0",
            "M40 12c8-12 16-12 24 0s16 12 24 0 16-12 24 0 16 12 24 0 16-12 24 0",
        ] {
            add_shape(&waves, "path", &[("class", "edge"), ("d", path)])?;
            add_shape(&waves, "path", &[("class", "line"), ("d", path)])?;
        }
        add_text(&shiver, "span", "", heading::FOOTSTEPS)?;
        let tremors = (0..MAX_TREMOR_MARKS)
            .map(|_| Tremor::new(&root))
            .collect::<Result<_, _>>()?;

        let sonar = SonarDial::new(&root)?;
        let map = MapSheet::new(&root)?;
        Ok(Self {
            palette: Palette::read(&root)?,
            root,
            shown: None,
            alert,
            stage,
            alert_fill,
            house,
            standing,
            collapsed,
            strain,
            notch,
            lives,
            paws,
            depth,
            sonar_slot,
            map_slot,
            charge_slot,
            hint,
            shiver,
            tremors,
            ouch,
            sonar,
            map,
        })
    }

    /// Clears everything from the previous attempt.
    pub fn reset(&mut self) -> Drawn {
        self.shown = None;
        self.map.forget_tunnels();
        self.set_map_open(false)
    }

    /// The window changed size, so the canvases may have to as well.
    pub fn resized(&mut self) -> Drawn {
        self.sonar.resized();
        self.map.resized();
        Ok(())
    }

    /// Opens the map, or closes it.
    pub fn toggle_map(&mut self) -> Drawn {
        self.set_map_open(!self.map.open)
    }

    fn set_map_open(&mut self, open: bool) -> Drawn {
        self.map.set_open(open);
        let slot = &self.map_slot.root;
        slot.toggle_attribute_with_force("data-open", open)?;
        Ok(())
    }

    /// Writes the player's own keys on the tools.
    pub fn show_keys(&self, controls: &Controls, layout: &KeyLayout) {
        for (slot, action) in [
            (&self.sonar_slot, GameAction::Sonar),
            (&self.map_slot, GameAction::Map),
            (&self.charge_slot, GameAction::Charge),
        ] {
            let key = text::binding(controls.binding(action), layout);
            slot.key.set_text_content(Some(&key));
        }
    }

    pub fn update(&mut self, view: &HudView<'_>, values: HudValues) -> Drawn {
        self.sonar.update(view, &self.palette)?;
        self.map.update(view, &self.palette)?;
        let shown = self.shown.replace(values);
        let shown = shown.as_ref();
        if shown == Some(&values) {
            return Ok(());
        }

        if values.changed(shown, |v| v.stage) {
            self.alert
                .set_attribute("data-stage", stage_name(values.stage))?;
            self.stage.set_text_content(Some(text::stage(values.stage)));
            kick(&self.alert)?;
        }
        if values.changed(shown, |v| v.alert_percent) {
            grow(&self.alert_fill, "scaleX", values.alert_percent)?;
        }
        if values.changed(shown, |v| (v.collapse_percent, v.target_percent)) {
            self.show_collapse(&values, shown)?;
        }
        if values.changed(shown, text::house_state) {
            self.strain
                .set_text_content(Some(text::house_state(&values)));
        }
        if values.changed(shown, |v| v.strain) {
            let cracks = (values.strain as u8).to_string();
            self.house.set_attribute("data-cracks", &cracks)?;
            if shown.is_some_and(|shown| values.strain > shown.strain) {
                kick(&self.house)?;
            }
        }
        if values.changed(shown, |v| v.hits_left) {
            self.show_lives(&values, shown)?;
        }
        if values.changed(shown, |v| v.depth_dm) {
            let depth = text::depth(values.depth_dm);
            self.depth.set_text_content(Some(&depth));
        }
        if values.changed(shown, |v| v.sonar_wait) {
            self.sonar_slot.show(values.sonar_wait)?;
        }
        if values.changed(shown, |v| v.has_map) {
            self.map_slot.show(values.has_map.then_some(0))?;
        }
        if values.changed(shown, |v| v.charges) {
            let empty = values
                .charges
                .map(|c| if c == 0 { COOLDOWN_STEPS } else { 0 });
            self.charge_slot.show(empty)?;
            let count = values.charges.map(|charges| format!("\u{d7}{charges}"));
            self.charge_slot.count.set_text_content(count.as_deref());
        }
        if values.changed(shown, |v| v.hint) {
            self.hint.set_hidden(values.hint.is_none());
            if let Some(hint) = values.hint {
                self.hint.set_text_content(Some(&text::hint(hint)));
                kick(&self.hint)?;
            }
        }
        if values.changed(shown, |v| v.tremors.shiver) {
            fade(&self.shiver, values.tremors.shiver)?;
        }
        if values.changed(shown, |v| v.tremors.marks) {
            let before = shown.map(|v| v.tremors.marks).unwrap_or_default();
            for ((tremor, mark), before) in
                self.tremors.iter().zip(values.tremors.marks).zip(before)
            {
                if shown.is_none() || mark != before {
                    tremor.show(mark, before)?;
                }
            }
        }
        Ok(())
    }

    fn show_collapse(&self, values: &HudValues, shown: Option<&HudValues>) -> Drawn {
        let (percent, target) = (values.collapse_percent, values.target_percent);
        grow(&self.standing, "scaleY", 100 - percent)?;
        self.collapsed
            .set_text_content(Some(&text::collapsed(percent, target)));
        // The house empties from the top, so the goal sits that far down.
        let notch = format!("translateY({}%)", target);
        self.notch.style().set_property("transform", &notch)?;
        if shown.is_some() {
            kick(&self.house)?;
        }
        Ok(())
    }

    fn show_lives(&self, values: &HudValues, shown: Option<&HudValues>) -> Drawn {
        for (index, paw) in self.paws.iter().enumerate() {
            paw.toggle_attribute_with_force("data-lost", index >= values.hits_left.into())?;
        }
        let label = text::lives(values.hits_left, LIVES);
        self.lives.set_attribute("aria-label", &label)?;
        if shown.is_some_and(|shown| values.hits_left < shown.hits_left) {
            kick(&self.lives)?;
            kick(&self.ouch)?;
        }
        Ok(())
    }
}

impl Slot {
    fn new(parent: &Element, icon: pictures::Icon) -> Result<Self, JsValue> {
        let root = add_html(parent, "div", "slot")?;
        pictures::icon(&root, "icon", icon)?;
        let cover = add_html(&root, "i", "cover")?;
        let count = add(&root, "span", "count")?;
        let key = add(&root, "kbd", "cap")?;
        Ok(Self {
            root,
            key,
            cover,
            count,
        })
    }

    /// `wait` is how much of the slot to cover, or `None` to hide the slot.
    fn show(&self, wait: Option<u8>) -> Drawn {
        self.root.set_hidden(wait.is_none());
        let wait = wait.unwrap_or(0);
        self.root
            .toggle_attribute_with_force("data-waiting", wait > 0)?;
        let part = f32::from(wait) / f32::from(COOLDOWN_STEPS);
        self.cover
            .style()
            .set_property("transform", &format!("scaleY({part})"))
    }
}

impl Tremor {
    fn new(parent: &Element) -> Result<Self, JsValue> {
        let root = add_html(parent, "div", "tremor")?;
        root.set_hidden(true);
        let arcs = add_svg(&root, "arcs", "0 0 160 60")?;
        for path in [
            "M10 34Q80-14 150 34",
            "M36 46Q80 14 124 46",
            "M60 56Q80 42 100 56",
        ] {
            add_shape(&arcs, "path", &[("class", "edge"), ("d", path)])?;
            add_shape(&arcs, "path", &[("class", "line"), ("d", path)])?;
        }
        let who = add_html(&root, "span", "who")?;
        use mole_gear::vibration::GuardKind;
        let boot = pictures::icon(&who, "icon", pictures::guard(GuardKind::Homeowner))?;
        let dog = pictures::icon(&who, "icon", pictures::guard(GuardKind::Dog))?;
        let name = add(&who, "b", "")?;
        Ok(Self {
            root,
            who,
            name,
            boot,
            dog,
        })
    }

    fn show(&self, mark: Option<TremorMark>, before: Option<TremorMark>) -> Drawn {
        use mole_gear::vibration::GuardKind;
        fade(&self.root, mark.map_or(0, |mark| mark.strength))?;
        let Some(mark) = mark else { return Ok(()) };
        if before.map(|m| m.degrees) != Some(mark.degrees) {
            let angle = f64::from(mark.degrees).to_radians();
            let (x, y) = TREMOR_ELLIPSE;
            let place = format!(
                "translate({:.1}vw, {:.1}vh) rotate({}deg)",
                angle.sin() * x,
                -angle.cos() * y,
                mark.degrees
            );
            self.root.style().set_property("transform", &place)?;
            // Keeps the name upright while the arcs turn.
            let upright = format!("rotate({}deg)", -mark.degrees);
            self.who.style().set_property("transform", &upright)?;
        }
        if before.map(|m| m.guard) != Some(mark.guard) {
            self.who.set_hidden(mark.guard.is_none());
            self.name.set_text_content(mark.guard.map(text::guard));
            let is_dog = mark.guard == Some(GuardKind::Dog);
            self.dog.toggle_attribute_with_force("hidden", !is_dog)?;
            self.boot.toggle_attribute_with_force("hidden", is_dog)?;
        }
        Ok(())
    }
}

/// A little house that empties from the top as the real one comes down. Returns
/// the part still standing and the line at the goal.
fn house_meter(parent: &Element) -> Result<(HtmlElement, HtmlElement), JsValue> {
    let frame = add(parent, "div", "house-shape")?;
    let filling = add(&frame, "div", "filling")?;
    let standing = add_html(&filling, "i", "")?;
    let picture = add_svg(&frame, "", "0 0 60 60")?;
    add_shape(&picture, "path", &[("class", "n"), ("d", HOUSE)])?;
    for (class, path) in [
        ("n crack c1", "M41 57l-5-9 6-6-3-8"),
        ("n crack c2", "M18 24l5 7-5 7 6 6"),
        ("n crack c3", "M31 5l-4 9 7 5-4 8 6 5"),
    ] {
        add_shape(&picture, "path", &[("class", class), ("d", path)])?;
    }
    let notch = add_html(&frame, "i", "notch")?;
    Ok((standing, notch))
}

/// The same outline as the `clip-path` in the stylesheet.
const HOUSE: &str = "M30 3 57 27 51 28 52 57 8 57 9 28 3 28z";

fn stage_name(stage: AlertStage) -> &'static str {
    match stage {
        AlertStage::Calm => "calm",
        AlertStage::Curious => "curious",
        AlertStage::Alert => "alert",
        AlertStage::Hunting => "hunting",
    }
}

fn grow(element: &HtmlElement, axis: &str, percent: u8) -> Drawn {
    let part = f32::from(percent) / 100.0;
    element
        .style()
        .set_property("transform", &format!("{axis}({part})"))
}

fn fade(element: &HtmlElement, strength: u8) -> Drawn {
    element.set_hidden(strength == 0);
    let part = f32::from(strength) / f32::from(TREMOR_STEPS);
    // Even the faintest footstep has to be seen.
    element
        .style()
        .set_property("opacity", &format!("{:.2}", 0.35 + 0.65 * part))
}
