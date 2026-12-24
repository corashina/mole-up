//! The display during a fight. Elements are made once; afterwards only values that changed on
//! screen are written.
//!
//! Every kind of message has a lane of its own, and the lanes are cells of one grid. So messages
//! push each other away instead of lying on top of each other, at every window and text size.

use super::build::{add, add_html, add_shape, add_svg, add_text, kick};
use super::family::FamilyPanel;
use super::guide::turn;
use super::pictures::{self, Icon};
use crate::controls::{Controls, GameAction};
use crate::fight::{
    AimValue, CALL_PLACES, Condition, Earnings, FightValues, FightView, GARDEN_PLACES, HAND_PLACES,
    HouseValues, MAX_THREATS, PhoneLine, PhoneValues, Prompt, Readiness, Refusal, STEPS,
    ThreatValues, Tool, ToolValues, Tools,
};
use crate::text::{self, KeyLayout, fight as words, heading};
use wars_tools::{Control, Item, Supply};
use wasm_bindgen::JsValue;
use web_sys::{Element, HtmlElement};

type Drawn = Result<(), JsValue>;

/// A circle around the middle of a square of 100.
const RING: &str = "M50 10a40 40 0 1 1-.01 0z";
/// Four corners around the place that a call would hit.
const CORNERS: &str = "M22 36V22h14M64 22h14v14M78 64v14H64M36 78H22V64";
const CROSS: &str = "M34 34l32 32M66 34 34 66";
/// Points away from the middle of the screen, to where an attack lands.
const BEARING: &str = "M20 6 34 28 20 22 6 28z";

fn tool_icon(tool: Tool) -> Icon {
    match tool {
        Tool::Rocks => pictures::ROCK,
        Tool::Item(item) => pictures::tool(item.id()),
    }
}

fn supply_icon(supply: Supply) -> Icon {
    match supply {
        Supply::Stones => pictures::ROCK,
        Supply::Potatoes => pictures::tool(Item::Cannon.id()),
        Supply::Rockets => pictures::tool(Item::Fireworks.id()),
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
    /// What the player carries to the machines, by [`Supply::index`].
    carried: Vec<(HtmlElement, Element)>,
    /// What the player has in both arms.
    haul: HtmlElement,
    haul_name: Element,
    hand: Bar<HAND_PLACES>,
    calls: Bar<CALL_PLACES>,
    garden: Bar<GARDEN_PLACES>,
    family: FamilyPanel,
    /// The key that opens the arsenal.
    all_key: Element,
    /// What is printed on the key of each carried tool.
    keys: [String; GameAction::TOOLS.len()],
    /// The name of what the player has just taken in the hand.
    in_hand: HtmlElement,
    phone: HtmlElement,
    phone_name: Element,
    price: Element,
    call_key: HtmlElement,
    line: Element,
    aim: Element,
    power: Element,
    prompt: HtmlElement,
    prompt_key: Element,
    prompt_text: Element,
    prompt_done: HtmlElement,
    threats: [Threat; MAX_THREATS],
    bearing: HtmlElement,
    top: Element,
    hints: Element,
    messages: Element,
    refusal: HtmlElement,
    knock: Element,
    down: HtmlElement,
    down_text: Element,
}

struct House {
    root: Element,
    left: HtmlElement,
    destroyed: Element,
    condition: Element,
}

/// Tools of one kind, with a name and a place of their own.
struct Bar<const N: usize> {
    root: Element,
    /// The line above the tools. It has room for something that belongs to them.
    head: Element,
    places: Vec<Place>,
}

struct Place {
    root: HtmlElement,
    picture: Element,
    cover: HtmlElement,
    seconds: Element,
    ammo: Element,
    price: HtmlElement,
    price_count: Element,
    key: HtmlElement,
}

struct Threat {
    root: HtmlElement,
    picture: Element,
    seconds: Element,
    what: Element,
    advice: Element,
}

impl FightDisplay {
    pub fn new(parent: &Element) -> Result<Self, JsValue> {
        let root = add_html(parent, "div", "fight")?;
        root.set_hidden(true);
        let knock = add(&root, "div", "knock")?;
        let top = add(&root, "div", "top")?;
        let score = add(&top, "div", "panel score")?;
        let yours = House::new(&score, "yours", heading::YOUR_HOUSE)?;
        let theirs = House::new(&score, "theirs", heading::THEIR_HOUSE)?;
        let attacks = add(&top, "div", "attacks")?;
        let threat = || Threat::new(&attacks);
        let threats = [threat()?, threat()?, threat()?];
        let hints = add(&root, "div", "hints")?;

        let family = FamilyPanel::new(&root)?;
        let garden = Bar::new(&root, "garden", words::GARDEN)?;
        let supplies = add(&garden.head, "span", "supplies")?;
        let supply = |icon: Icon, name: &str| {
            let kind = add_html(&supplies, "span", "supply")?;
            kind.set_attribute("aria-label", name)?;
            kind.set_hidden(true);
            pictures::icon(&kind, "icon", icon)?;
            let count = add(&kind, "b", "")?;
            Ok::<_, JsValue>((kind, count))
        };
        let (planks, planks_count) = supply(pictures::PLANKS, words::PLANKS)?;
        let carried = Supply::ALL.map(|kind| supply(supply_icon(kind), words::supply(kind)));
        let carried = carried.into_iter().collect::<Result<_, JsValue>>()?;

        let haul = add_html(&garden.root, "p", "supply haul")?;
        haul.set_hidden(true);
        let haul_name = add(&haul, "b", "")?;

        let messages = add(&root, "div", "messages")?;
        let refusal = add_html(&messages, "p", "panel refusal")?;
        refusal.set_attribute("role", "status")?;
        refusal.set_hidden(true);

        let hands = add(&root, "div", "hands")?;
        let phone = add_html(&hands, "div", "panel phone")?;
        phone.set_hidden(true);
        let head = add(&phone, "p", "head")?;
        let phone_name = add(&head, "b", "")?;
        let cost = add(&head, "span", "cost")?;
        pictures::icon(&cost, "icon", pictures::COIN)?;
        let price = add(&cost, "b", "")?;
        let next = add(&phone, "p", "")?;
        let call_key = add_html(&next, "kbd", "cap")?;
        let line = add(&next, "span", "")?;
        let in_hand = add_html(&hands, "span", "panel in-hand")?;
        // Every place says its own name.
        in_hand.set_attribute("aria-hidden", "true")?;
        let belt = add(&hands, "div", "belt")?;
        let hand = Bar::new(&belt, "hand", words::HAND)?;
        let all = add(&hand.head, "span", "all-tools")?;
        let all_key = add(&all, "kbd", "cap")?;
        add_text(&all, "span", "", words::ALL_TOOLS)?;
        let calls = Bar::new(&belt, "calls", words::CALLS)?;
        let purse = add_html(&calls.head, "span", "purse")?;
        pictures::icon(&purse, "icon", pictures::COIN)?;
        let coins = add(&purse, "b", "")?;
        coins.set_attribute("aria-label", words::COINS)?;
        let change = add(&purse, "span", "change")?;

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

        let bearing = add_html(&root, "div", "bearing")?;
        bearing.set_hidden(true);
        let arrow = add_svg(&bearing, "", "0 0 40 40")?;
        add_shape(&arrow, "path", &[("class", "y"), ("d", BEARING)])?;

        let prompt = add_html(&root, "div", "panel prompt")?;
        prompt.set_hidden(true);
        let prompt_key = add(&prompt, "kbd", "cap")?;
        let prompt_text = add(&prompt, "span", "")?;
        let done = add(&prompt, "div", "done")?;
        let prompt_done = add_html(&done, "i", "")?;

        let down = add_html(&root, "div", "panel down")?;
        down.set_hidden(true);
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
            carried,
            haul,
            haul_name,
            hand,
            calls,
            garden,
            family,
            all_key,
            keys: Default::default(),
            in_hand,
            phone,
            phone_name,
            price,
            call_key,
            line,
            aim,
            power,
            prompt,
            prompt_key,
            prompt_text,
            prompt_done,
            threats,
            bearing,
            top,
            hints,
            messages,
            refusal,
            knock,
            down,
            down_text,
        })
    }

    /// The lane below the damage of both houses.
    pub fn top(&self) -> &Element {
        &self.top
    }

    /// Where the cards for new players go.
    pub fn hints(&self) -> &Element {
        &self.hints
    }

    /// Where lines at the bottom of the screen go.
    pub fn messages(&self) -> &Element {
        &self.messages
    }

    /// Clears everything from the previous fight.
    pub fn reset(&mut self) {
        self.shown = None;
        self.earnings = Earnings::default();
        self.root.set_hidden(true);
    }

    /// Writes the player's own keys on the display.
    pub fn show_keys(&mut self, controls: &Controls, layout: &KeyLayout) {
        self.keys = GameAction::TOOLS.map(|tool| text::binding(controls.binding(tool), layout));
        let key = text::binding(controls.binding(GameAction::Interact), layout);
        self.prompt_key.set_text_content(Some(&key));
        let key = text::binding(controls.binding(GameAction::Use), layout);
        self.call_key.set_text_content(Some(&key));
        let key = text::binding(controls.binding(GameAction::Arsenal), layout);
        self.all_key.set_text_content(Some(&key));
        self.family.show_keys(controls, layout);
        // The tools take their keys over the next time it is written.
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
        for (house, now, before) in [
            (&self.yours, values.yours, shown.map(|s| s.yours)),
            (&self.theirs, values.theirs, shown.map(|s| s.theirs)),
        ] {
            if before != Some(now) {
                house.show(now, before)?;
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
        if changed(&values, shown, |v| v.carried) {
            for ((kind, count), many) in self.carried.iter().zip(values.carried) {
                kind.set_hidden(many == 0);
                count.set_text_content(Some(&format!("\u{d7}{many}")));
            }
        }
        if changed(&values, shown, |v| v.haul) {
            self.haul.set_hidden(values.haul.is_none());
            let name = values.haul.map(words::haul);
            self.haul_name.set_text_content(name.as_deref());
        }
        if changed(&values, shown, |v| v.tools) {
            self.show_tools(&values, shown)?;
        }
        if changed(&values, shown, |v| v.family) {
            self.family.show(values.family, shown.map(|s| s.family))?;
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
        if changed(&values, shown, |v| v.threats) {
            self.show_threats(values.threats, shown.map(|s| s.threats).unwrap_or_default())?;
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
        let (now, before) = (&values.tools, shown.map(|shown| &shown.tools));
        self.hand
            .show(&now.hand, before.map(|b| &b.hand), &self.keys)?;
        self.calls
            .show(&now.calls, before.map(|b| &b.calls), &self.keys)?;
        self.garden
            .show(&now.garden, before.map(|b| &b.garden), &self.keys)?;
        let in_hand = now.in_use();
        if let Some(tool) = in_hand
            && before.and_then(Tools::in_use) != in_hand
        {
            self.in_hand.set_text_content(Some(words::tool(tool)));
            kick(&self.in_hand)?;
        }
        Ok(())
    }

    fn show_threats(
        &self,
        threats: [Option<ThreatValues>; MAX_THREATS],
        before: [Option<ThreatValues>; MAX_THREATS],
    ) -> Drawn {
        let known = |attack| before.iter().flatten().any(|old| old.attack == attack);
        for (index, lane) in self.threats.iter().enumerate() {
            if threats[index] != before[index] {
                let new = threats[index].is_some_and(|threat| !known(threat.attack));
                lane.show(threats[index], before[index], new)?;
            }
        }
        // It points to the next one that lands. Whoever stands under it has to run anywhere.
        let way = threats[0].filter(|threat| !threat.on_you);
        self.bearing.set_hidden(way.is_none());
        match way {
            Some(threat) => turn(&self.bearing, threat.degrees),
            None => Ok(()),
        }
    }

    fn show_phone(&self, phone: Option<PhoneValues>, before: Option<PhoneValues>) -> Drawn {
        self.phone.set_hidden(phone.is_none());
        let Some(phone) = phone else { return Ok(()) };
        if before.map(|before| before.item) != Some(phone.item) {
            self.phone_name.set_text_content(Some(phone.item.name()));
        }
        self.price
            .set_text_content(Some(&words::price(phone.price)));
        self.line.set_text_content(Some(&words::phone(phone)));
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
            .set_text_content(Some(&words::prompt(prompt)));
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
        let root = add(parent, "div", &format!("home {side}"))?;
        let says = add(&root, "p", "")?;
        add_text(&says, "b", "", name)?;
        let condition = add(&says, "span", "condition")?;
        let destroyed = add(&says, "span", "share")?;
        let bar = add(&root, "div", "bar")?;
        let left = add_html(&bar, "i", "")?;
        Ok(Self {
            root,
            left,
            destroyed,
            condition,
        })
    }

    fn show(&self, now: HouseValues, before: Option<HouseValues>) -> Drawn {
        let width = f32::from(now.left_percent) / 100.0;
        self.left
            .style()
            .set_property("transform", &format!("scaleX({width})"))?;
        self.destroyed
            .set_text_content(Some(&words::destroyed(now)));
        self.condition
            .set_text_content(Some(&words::condition(now.condition)));
        let news = !matches!(now.condition, Condition::Quiet);
        self.root.toggle_attribute_with_force("data-news", news)?;
        if before.is_some_and(|before| now.destroyed_percent > before.destroyed_percent) {
            kick(&self.root)?;
        }
        Ok(())
    }
}

impl<const N: usize> Bar<N> {
    fn new(parent: &Element, class: &str, name: &str) -> Result<Self, JsValue> {
        let root = add(parent, "div", &format!("panel bar-of {class}"))?;
        let head = add(&root, "div", "head")?;
        add_text(&head, "span", "kind", name)?;
        let bar = add(&root, "div", "tool-bar")?;
        let places = (0..N).map(|_| Place::new(&bar)).collect::<Result<_, _>>()?;
        Ok(Self { root, head, places })
    }

    fn show(
        &self,
        now: &[Option<ToolValues>; N],
        before: Option<&[Option<ToolValues>; N]>,
        keys: &[String],
    ) -> Drawn {
        let empty = now.iter().all(Option::is_none);
        self.root.toggle_attribute_with_force("data-empty", empty)?;
        for (index, place) in self.places.iter().enumerate() {
            let old = before.map(|before| before[index]);
            if old != Some(now[index]) {
                let key = now[index].and_then(|tool| keys.get(tool.key?));
                place.show(now[index], old.flatten(), key.map(String::as_str))?;
            }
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
        let seconds = add(&root, "b", "seconds")?;
        let ammo = add(&root, "b", "ammo")?;
        let price = add_html(&root, "span", "cost")?;
        pictures::icon(&price, "coin", pictures::COIN)?;
        let price_count = add(&price, "b", "")?;
        let key = add_html(&root, "kbd", "")?;
        Ok(Self {
            root,
            picture,
            cover,
            seconds,
            ammo,
            price,
            price_count,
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
            pictures::icon(&self.picture, "icon hammer", pictures::HAMMER)?;
        }
        self.key.set_hidden(key.is_none());
        self.key.set_text_content(key);
        let label = words::tool_state(values);
        self.root.set_attribute("aria-label", &label)?;
        let (state, covered, seconds) = match values.readiness {
            Readiness::Ready if values.too_expensive => ("poor", 0, String::new()),
            Readiness::Ready => ("ready", 0, String::new()),
            Readiness::Waiting(left) => ("waiting", left, String::new()),
            Readiness::OnItsWay(seconds) => ("coming", 0, seconds.to_string()),
            Readiness::Broken => ("broken", 0, String::new()),
            Readiness::Empty => ("empty", 0, String::new()),
            Readiness::Off | Readiness::Stowed => ("off", 0, String::new()),
        };
        self.root.set_attribute("data-state", state)?;
        self.root
            .toggle_attribute_with_force("data-in-use", values.in_use)?;
        self.seconds.set_text_content(Some(&seconds));
        let ammo = match values.readiness {
            Readiness::Off => Some(words::OFF.to_owned()),
            Readiness::Stowed => Some(words::STOWED.to_owned()),
            _ => values.ammo.map(words::ammo),
        };
        self.ammo.set_text_content(ammo.as_deref());
        // While it is on its way, the seconds take the place of the price.
        let priced = values.price > 0 && seconds.is_empty();
        self.price.set_hidden(!priced);
        let price = values.price.to_string();
        self.price_count.set_text_content(Some(&price));
        scale(&self.cover, "scaleY", covered)?;
        // What works by itself all the time does not call for attention each time.
        let by_itself = matches!(values.tool, Tool::Item(item) if item.control() != Control::Aimed);
        let was_ready = |before: ToolValues| match before.readiness {
            Readiness::Ready => true,
            Readiness::Waiting(_) | Readiness::OnItsWay(_) => by_itself,
            _ => false,
        };
        let ready_again =
            values.readiness == Readiness::Ready && before.is_some_and(|before| !was_ready(before));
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
        let picture = add(&root, "span", "picture")?;
        let says = add(&root, "p", "")?;
        // The seconds are left out, or a screen reader would never stop.
        says.set_attribute("role", "alert")?;
        let what = add(&says, "b", "")?;
        let advice = add(&says, "span", "")?;
        let seconds = add(&root, "b", "seconds")?;
        Ok(Self {
            root,
            picture,
            seconds,
            what,
            advice,
        })
    }

    /// `new` says that nothing on the screen has warned of this attack yet.
    fn show(&self, threat: Option<ThreatValues>, before: Option<ThreatValues>, new: bool) -> Drawn {
        self.root.set_hidden(threat.is_none());
        let Some(threat) = threat else { return Ok(()) };
        // It is there already.
        let seconds = match threat.seconds {
            0 => "!".to_owned(),
            seconds => seconds.to_string(),
        };
        self.seconds.set_text_content(Some(&seconds));
        if before.map(|before| before.attack) != Some(threat.attack) {
            self.picture.set_text_content(None);
            pictures::icon(&self.picture, "icon", pictures::tool(threat.attack.id()))?;
        }
        let words = |threat| (words::threat(threat), words::threat_advice(threat));
        if before.map(words) != Some(words(threat)) {
            let (what, advice) = words(threat);
            self.what.set_text_content(Some(what));
            self.advice.set_text_content(advice);
        }
        self.root
            .toggle_attribute_with_force("data-on-you", threat.on_you)?;
        if new {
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
