//! The display during a fight. Elements are made once; afterwards only values that changed on
//! screen are written.

use super::build::{add, add_html, add_shape, add_svg, add_text, kick};
use super::guide::{ARROW, turn};
use super::pictures::{self, Icon};
use crate::controls::{Binding, Controls, GameAction};
use crate::fight::{
    AimValue, Condition, Earnings, FightValues, FightView, HouseValues, MAX_TOOLS, PhoneLine,
    PhoneValues, Prompt, Readiness, Refusal, STEPS, ThreatValues, Tool, ToolValues,
};
use crate::text::{self, KeyLayout, fight as words};
use wasm_bindgen::JsValue;
use web_sys::{Element, HtmlElement};

type Drawn = Result<(), JsValue>;

/// The key that uses what is within reach.
const USE_KEY: GameAction = GameAction::Charge;
/// The key that throws, shoots and calls.
const FIRE_KEY: GameAction = GameAction::Dig;
/// The keys that pick the carried tools, in the order of the tool bar.
const TOOL_KEYS: [Binding; MAX_TOOLS] = [
    Binding::Key("Digit1"),
    Binding::Key("Digit2"),
    Binding::Key("Digit3"),
    Binding::Key("Digit4"),
    Binding::Key("Digit5"),
    Binding::Key("Digit6"),
];

/// The outline of a house, in a square of 60. The stylesheet cuts the filling to the same shape.
const HOUSE: &str = "M30 3 57 27 51 28 52 57 8 57 9 28 3 28z";
const CRACKS: [&str; 3] = [
    "M41 57l-5-9 6-6-3-8",
    "M18 24l5 7-5 7 6 6",
    "M31 5l-4 9 7 5-4 8 6 5",
];
/// A circle around the middle of a square of 100.
const RING: &str = "M50 10a40 40 0 1 1-.01 0z";
/// Four corners around the place that a call would hit.
const CORNERS: &str = "M22 36V22h14M64 22h14v14M78 64v14H64M36 78H22V64";
const CROSS: &str = "M34 34l32 32M66 34 34 66";

const ROCK: Icon = &[
    ("stone", "M5 31 11 14 26 7l14 8 5 16-10 11-20 1z"),
    ("n", "M12 28l6-9 8-3"),
];
const CATAPULT: Icon = &[
    ("light", "M3 34l40-3 1 7-41 2z"),
    ("p", "M12 47c-4 0-7-2-7-6s3-6 7-6 6 3 6 6-2 6-6 6z"),
    ("p", "M36 46c-4 0-6-2-6-6s2-6 6-6 7 2 7 6-3 6-7 6z"),
    ("light", "M20 33 31 9l5 2-10 23z"),
    ("stone", "M27 9c-2-5 3-9 8-7s7 6 4 10-10 2-12-3z"),
];
const PHONE: Icon = &[
    ("a", "M13 4l22-1 2 41-23 1z"),
    ("glass", "M17 9l15-1 1 23-15 1z"),
    ("k", "M22 36h6v5h-6z"),
];
const PLANKS: Icon = &[
    ("light", "M3 13l41-4 1 10-41 4z"),
    ("light", "M4 28l40-2 1 10-41 3z"),
    ("k", "M8 16h3v3H8zM38 12h3v3h-3zM9 31h3v3H9zM38 29h3v3h-3z"),
];
const HAMMER: Icon = &[
    ("light", "M21 18l6-1 3 28-7 1z"),
    ("stone", "M8 6l29-3 4 7-3 9-28 1z"),
];
const PIANO: Icon = &[
    ("k", "M5 41V12C5 3 24 2 26 12c1 8 6 9 13 10 5 1 6 5 6 10v9z"),
    ("p", "M5 28l39 1v7H5z"),
    ("n", "M12 29v6M19 29v6M26 29v6M33 29v6M39 29v6"),
];
const STAR: Icon = &[("y", "M24 3l6 14 15 1-12 10 4 16-13-9-14 9 5-16L3 18l15-1z")];

fn tool_icon(tool: Tool) -> Icon {
    match tool {
        Tool::Rocks => ROCK,
        Tool::Catapult => CATAPULT,
        Tool::Phone => PHONE,
    }
}

pub(super) struct FightDisplay {
    root: HtmlElement,
    shown: Option<FightValues>,
    earnings: Earnings,
    shown_change: i64,
    yours: House,
    theirs: House,
    purse: HtmlElement,
    coins: Element,
    change: Element,
    planks: HtmlElement,
    planks_count: Element,
    bar: Element,
    places: Vec<Place>,
    /// What is printed on the key of each carried tool.
    keys: [String; MAX_TOOLS],
    phone: HtmlElement,
    price: Element,
    call_key: HtmlElement,
    line: Element,
    aim: Element,
    power: Element,
    prompt: HtmlElement,
    prompt_key: Element,
    prompt_text: Element,
    prompt_done: HtmlElement,
    threat: Threat,
    refusal: HtmlElement,
    knock: Element,
    down: HtmlElement,
    down_text: Element,
}

struct House {
    root: Element,
    standing: HtmlElement,
    destroyed: Element,
    condition: Element,
}

struct Place {
    root: HtmlElement,
    picture: Element,
    cover: HtmlElement,
    tell: Element,
    key: HtmlElement,
}

struct Threat {
    root: HtmlElement,
    arrow: Element,
    seconds: Element,
    what: Element,
    advice: Element,
}

impl FightDisplay {
    pub fn new(parent: &Element) -> Result<Self, JsValue> {
        let root = add_html(parent, "div", "fight")?;
        root.set_hidden(true);
        let knock = add(&root, "div", "knock")?;
        let yours = House::new(&root, "yours", words::YOUR_HOUSE)?;
        let theirs = House::new(&root, "theirs", words::THEIR_HOUSE)?;

        let purse = add_html(&root, "div", "sheet-card purse")?;
        pictures::icon(&purse, "icon", pictures::COIN)?;
        let coins = add(&purse, "b", "")?;
        coins.set_attribute("aria-label", words::COINS)?;
        let change = add(&purse, "span", "change")?;
        let planks = add_html(&purse, "span", "planks")?;
        planks.set_attribute("aria-label", words::PLANKS)?;
        pictures::icon(&planks, "icon", PLANKS)?;
        let planks_count = add(&planks, "b", "")?;

        let bar = add(&root, "div", "tool-bar")?;
        let places = (0..MAX_TOOLS)
            .map(|_| Place::new(&bar))
            .collect::<Result<_, _>>()?;

        let phone = add_html(&root, "div", "sheet-card phone")?;
        phone.set_hidden(true);
        pictures::icon(&phone, "icon", PIANO)?;
        let says = add(&phone, "div", "")?;
        let head = add(&says, "p", "head")?;
        add_text(&head, "b", "", words::PLANE)?;
        let cost = add(&head, "span", "cost")?;
        pictures::icon(&cost, "icon", pictures::COIN)?;
        let price = add(&cost, "b", "")?;
        let next = add(&says, "p", "")?;
        let call_key = add_html(&next, "kbd", "cap")?;
        let line = add(&next, "span", "")?;

        let aim = add_svg(&root, "aim", "0 0 100 100")?;
        for (class, path) in [
            ("dot edge", "M50 50h.01"),
            ("dot line", "M50 50h.01"),
            ("ring track", RING),
            ("corners edge", CORNERS),
            ("corners line", CORNERS),
            ("cross edge", CROSS),
            ("cross line", CROSS),
        ] {
            add_shape(&aim, "path", &[("class", class), ("d", path)])?;
        }
        let power = [("class", "ring fill"), ("d", RING), ("pathLength", "100")];
        let power = add_shape(&aim, "path", &power)?;

        let prompt = add_html(&root, "div", "prompt")?;
        prompt.set_hidden(true);
        let prompt_key = add(&prompt, "kbd", "cap")?;
        let prompt_text = add(&prompt, "span", "")?;
        let done = add(&prompt, "div", "done")?;
        let prompt_done = add_html(&done, "i", "")?;

        let threat = Threat::new(&root)?;
        let refusal = add_html(&root, "p", "refusal")?;
        refusal.set_attribute("role", "status")?;
        refusal.set_hidden(true);

        let down = add_html(&root, "div", "down")?;
        down.set_hidden(true);
        let stars = add(&down, "div", "stars")?;
        for _ in 0..3 {
            pictures::icon(&stars, "icon", STAR)?;
        }
        let down_text = add(&down, "b", "")?;
        Ok(Self {
            root,
            shown: None,
            earnings: Earnings::default(),
            shown_change: 0,
            yours,
            theirs,
            purse,
            coins,
            change,
            planks,
            planks_count,
            bar,
            places,
            keys: Default::default(),
            phone,
            price,
            call_key,
            line,
            aim,
            power,
            prompt,
            prompt_key,
            prompt_text,
            prompt_done,
            threat,
            refusal,
            knock,
            down,
            down_text,
        })
    }

    /// Clears everything from the previous fight.
    pub fn reset(&mut self) {
        self.shown = None;
        self.earnings = Earnings::default();
        self.root.set_hidden(true);
    }

    /// Writes the player's own keys on the display.
    pub fn show_keys(&mut self, controls: &Controls, layout: &KeyLayout) {
        self.keys = TOOL_KEYS.map(|key| text::binding(key, layout));
        let key = text::binding(controls.binding(USE_KEY), layout);
        self.prompt_key.set_text_content(Some(&key));
        let key = text::binding(controls.binding(FIRE_KEY), layout);
        self.call_key.set_text_content(Some(&key));
        // The tool bar takes its keys over the next time it is written.
        self.shown = None;
    }

    pub fn update(&mut self, view: &FightView<'_>, refusal: Option<Refusal>, now_ms: f64) -> Drawn {
        let change = self.earnings.update(view.coins, now_ms);
        self.show_change(change)?;
        let values = FightValues::new(view, refusal);
        let shown = self.shown.replace(values);
        if shown == Some(values) {
            return Ok(());
        }
        if shown.is_none() {
            self.root.set_hidden(false);
        }
        let shown = shown.as_ref();
        let target = values.target_percent;
        let target_changed = shown.is_none_or(|shown| shown.target_percent != target);
        for (house, now, before) in [
            (&self.yours, values.yours, shown.map(|s| s.yours)),
            (&self.theirs, values.theirs, shown.map(|s| s.theirs)),
        ] {
            if target_changed || before != Some(now) {
                house.show(now, target, before)?;
            }
        }
        if changed(&values, shown, |v| v.coins) {
            let coins = values.coins.to_string();
            self.coins.set_text_content(Some(&coins));
        }
        if changed(&values, shown, |v| v.planks) {
            self.planks.set_hidden(values.planks.is_none());
            let count = values.planks.map(|count| format!("\u{d7}{count}"));
            self.planks_count.set_text_content(count.as_deref());
        }
        if changed(&values, shown, |v| v.tools) {
            self.show_tools(&values, shown)?;
        }
        if changed(&values, shown, |v| v.phone) {
            self.show_phone(values.phone, shown.and_then(|s| s.phone))?;
        }
        if changed(&values, shown, |v| v.aim) {
            self.show_aim(values.aim)?;
        }
        if changed(&values, shown, |v| v.prompt) {
            self.show_prompt(values.prompt)?;
        }
        if changed(&values, shown, |v| v.threat) {
            self.threat
                .show(values.threat, shown.and_then(|s| s.threat))?;
        }
        if changed(&values, shown, |v| v.down_s) {
            self.show_down(values.down_s, shown.map_or(0, |s| s.down_s))?;
        }
        if changed(&values, shown, |v| v.refusal) {
            self.refusal.set_hidden(values.refusal.is_none());
            let words = values.refusal.map(words::refusal);
            self.refusal.set_text_content(words);
        }
        Ok(())
    }

    fn show_change(&mut self, change: i64) -> Drawn {
        if change == self.shown_change {
            return Ok(());
        }
        self.shown_change = change;
        // The old number stays while it fades.
        if change != 0 {
            let words = words::coins_change(change);
            self.change.set_text_content(Some(&words));
            kick(&self.change)?;
        }
        self.purse
            .toggle_attribute_with_force("data-change", change != 0)?;
        Ok(())
    }

    fn show_tools(&self, values: &FightValues, shown: Option<&FightValues>) -> Drawn {
        let any = values.tools.iter().any(Option::is_some);
        self.bar.toggle_attribute_with_force("hidden", !any)?;
        let before = shown.map_or([None; MAX_TOOLS], |shown| shown.tools);
        for (index, place) in self.places.iter().enumerate() {
            if shown.is_none() || values.tools[index] != before[index] {
                let key = values.keys()[index].map(|key| self.keys[key].as_str());
                place.show(values.tools[index], before[index], key)?;
            }
        }
        Ok(())
    }

    fn show_phone(&self, phone: Option<PhoneValues>, before: Option<PhoneValues>) -> Drawn {
        self.phone.set_hidden(phone.is_none());
        let Some(phone) = phone else { return Ok(()) };
        self.price.set_text_content(Some(&phone.price.to_string()));
        self.line.set_text_content(Some(&words::phone(phone.line)));
        let ready = phone.line == PhoneLine::ReadyToCall;
        self.call_key.set_hidden(!ready);
        if before.is_none() {
            kick(&self.phone)?;
        }
        Ok(())
    }

    fn show_aim(&self, aim: AimValue) -> Drawn {
        let kind = match aim {
            AimValue::Look => "look",
            AimValue::Power(STEPS) => "full",
            AimValue::Power(_) => "power",
            AimValue::Mark { allowed: true } => "mark",
            AimValue::Mark { allowed: false } => "no",
        };
        self.aim.set_attribute("data-aim", kind)?;
        if let AimValue::Power(steps) = aim {
            let percent = f32::from(steps) / f32::from(STEPS) * 100.0;
            // The gap is longer than the ring, so no second piece shows.
            let dashes = format!("{percent} 200");
            self.power.set_attribute("stroke-dasharray", &dashes)?;
        }
        Ok(())
    }

    fn show_prompt(&self, prompt: Option<(Prompt, u8)>) -> Drawn {
        self.prompt.set_hidden(prompt.is_none());
        let Some((prompt, done)) = prompt else {
            return Ok(());
        };
        self.prompt_text
            .set_text_content(Some(words::prompt(prompt)));
        self.prompt
            .toggle_attribute_with_force("data-held", prompt.is_held())?;
        scale(&self.prompt_done, "scaleX", done)
    }

    fn show_down(&self, seconds: u8, before: u8) -> Drawn {
        self.down.set_hidden(seconds == 0);
        if seconds > 0 {
            self.down_text.set_text_content(Some(&words::down(seconds)));
        }
        if before == 0 && seconds > 0 {
            kick(&self.knock)?;
        }
        Ok(())
    }
}

impl House {
    fn new(parent: &Element, side: &str, name: &str) -> Result<Self, JsValue> {
        let root = add(parent, "div", &format!("sheet-card home {side}"))?;
        let shape = add(&root, "div", "shape")?;
        let filling = add(&shape, "div", "filling")?;
        let standing = add_html(&filling, "i", "")?;
        let picture = add_svg(&shape, "", "0 0 60 60")?;
        add_shape(&picture, "path", &[("class", "n"), ("d", HOUSE)])?;
        for path in CRACKS {
            add_shape(&picture, "path", &[("class", "n crack"), ("d", path)])?;
        }
        let says = add(&root, "div", "")?;
        add_text(&says, "b", "", name)?;
        let destroyed = add(&says, "span", "")?;
        let condition = add(&says, "span", "condition")?;
        Ok(Self {
            root,
            standing,
            destroyed,
            condition,
        })
    }

    fn show(&self, now: HouseValues, target: u8, before: Option<HouseValues>) -> Drawn {
        let height = f32::from(now.left_percent) / 100.0;
        self.standing
            .style()
            .set_property("transform", &format!("scaleY({height})"))?;
        self.destroyed
            .set_text_content(Some(&words::destroyed(now, target)));
        self.condition
            .set_text_content(Some(&words::condition(now.condition)));
        let cracking = matches!(now.condition, Condition::Cracking(_));
        self.root
            .toggle_attribute_with_force("data-cracking", cracking)?;
        let trouble = matches!(now.condition, Condition::Trouble | Condition::Lost);
        self.root
            .toggle_attribute_with_force("data-trouble", trouble)?;
        if before.is_some_and(|before| now.destroyed_percent > before.destroyed_percent) {
            kick(&self.root)?;
        }
        Ok(())
    }
}

impl Place {
    fn new(parent: &Element) -> Result<Self, JsValue> {
        let root = add_html(parent, "div", "place")?;
        root.set_hidden(true);
        root.set_attribute("role", "img")?;
        let picture = add(&root, "span", "")?;
        let cover = add_html(&root, "i", "cover")?;
        let tell = add(&root, "b", "tell")?;
        let key = add_html(&root, "kbd", "cap")?;
        Ok(Self {
            root,
            picture,
            cover,
            tell,
            key,
        })
    }

    fn show(
        &self,
        values: Option<ToolValues>,
        before: Option<ToolValues>,
        key: Option<&str>,
    ) -> Drawn {
        self.root.set_hidden(values.is_none());
        let Some(values) = values else { return Ok(()) };
        if before.map(|before| before.tool) != Some(values.tool) {
            self.picture.set_text_content(None);
            pictures::icon(&self.picture, "icon", tool_icon(values.tool))?;
            pictures::icon(&self.picture, "icon hammer", HAMMER)?;
        }
        self.key.set_hidden(key.is_none());
        self.key.set_text_content(key);
        let label = words::tool_state(values);
        self.root.set_attribute("aria-label", &label)?;
        let (state, covered, note) = match values.readiness {
            Readiness::Ready if values.too_expensive => ("poor", 0, String::new()),
            Readiness::Ready => ("ready", 0, String::new()),
            Readiness::Waiting(left) => ("waiting", left, String::new()),
            Readiness::OnItsWay(seconds) => ("coming", 0, seconds.to_string()),
            Readiness::Broken => ("broken", 0, words::BROKEN.to_owned()),
        };
        self.root.set_attribute("data-state", state)?;
        self.root
            .toggle_attribute_with_force("data-in-use", values.in_use)?;
        self.tell.set_text_content(Some(&note));
        scale(&self.cover, "scaleY", covered)?;
        let ready_again = values.readiness == Readiness::Ready
            && before.is_some_and(|before| before.readiness != Readiness::Ready);
        let picked = values.in_use && before.is_some_and(|before| !before.in_use);
        if ready_again || picked {
            kick(&self.root)?;
        }
        Ok(())
    }
}

impl Threat {
    fn new(parent: &Element) -> Result<Self, JsValue> {
        let root = add_html(parent, "div", "threat")?;
        root.set_hidden(true);
        let arrow = add_svg(&root, "arrow", "0 0 40 40")?;
        add_shape(&arrow, "path", &[("class", "p"), ("d", ARROW)])?;
        let says = add(&root, "div", "")?;
        // The seconds are left out, or a screen reader would never stop.
        says.set_attribute("role", "alert")?;
        let what = add(&says, "b", "")?;
        let advice = add(&says, "span", "")?;
        let seconds = add(&root, "b", "seconds")?;
        Ok(Self {
            root,
            arrow,
            seconds,
            what,
            advice,
        })
    }

    fn show(&self, threat: Option<ThreatValues>, before: Option<ThreatValues>) -> Drawn {
        self.root.set_hidden(threat.is_none());
        let Some(threat) = threat else { return Ok(()) };
        self.seconds
            .set_text_content(Some(&threat.seconds.to_string()));
        turn(&self.arrow, threat.degrees)?;
        let words = |threat| (words::threat(threat), words::threat_advice(threat));
        if before.map(words) != Some(words(threat)) {
            let (what, advice) = words(threat);
            self.what.set_text_content(Some(what));
            self.advice.set_text_content(Some(advice));
        }
        self.root
            .toggle_attribute_with_force("data-on-you", threat.on_you)?;
        if before.is_none_or(|before| before.attack != threat.attack) {
            kick(&self.root)?;
        }
        Ok(())
    }
}

fn changed<T: PartialEq>(
    values: &FightValues,
    shown: Option<&FightValues>,
    value: fn(&FightValues) -> T,
) -> bool {
    shown.is_none_or(|shown| value(shown) != value(values))
}

/// Shrinks an element to a part given in [`STEPS`].
fn scale(element: &HtmlElement, axis: &str, steps: u8) -> Drawn {
    let part = f32::from(steps) / f32::from(STEPS);
    element
        .style()
        .set_property("transform", &format!("{axis}({part})"))
}
