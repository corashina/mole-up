//! The display during a fight. Elements are made once; afterwards only values that changed on
//! screen are written.
//!
//! Every kind of message has a lane of its own, and the lanes are cells of one grid. So messages
//! push each other away instead of lying on top of each other, at every window and text size.

use super::build::{add, add_html, add_shape, add_svg, add_text, kick};
use super::family::FamilyPanel;
use super::goods::{icon as tool_icon, sign};
use super::guide::turn;
use super::pictures::{self, Icon};
use crate::arsenal::{PLANKS, role};
use crate::controls::{Controls, GameAction};
use crate::fight::{
    AimValue, CueValue, Earnings, FightValues, FightView, HouseValues, Line, MAX_THREATS, Named,
    PhoneLine, Prompt, ROW_PLACES, Readiness, Refusal, Row, STEPS, ThreatValues, Tool, ToolValues,
};
use crate::screens::Pick;
use crate::text::{self, KeyLayout, fight as words, heading};
use wars_gear::Shop;
use wars_levels::Role;
use wars_tools::{Control, Item, Supply};
use wasm_bindgen::JsValue;
use web_sys::{Element, HtmlElement};

type Drawn = Result<(), JsValue>;

/// A circle around the middle of a square of 100.
const RING: &str = "M50 10a40 40 0 1 1-.01 0z";
/// Four corners around the place that a call would hit.
const CORNERS: &str = "M22 36V22h14M64 22h14v14M78 64v14H64M36 78H22V64";
const CROSS: &str = "M34 34l32 32M66 34 34 66";
/// A crack through a wall, in a square of 40.
const CRACK: &str = "M23 3 15 16 25 21 13 37";
/// Points away from the middle of the screen, to where an attack lands.
const BEARING: &str = "M20 6 34 28 20 22 6 28z";

/// Where the ring for the right moment starts and where it meets the aim, as parts of [`RING`].
const CUE: [f32; 2] = [2.2, 0.5];

fn picture_of(tool: Tool) -> Icon {
    match tool {
        Tool::Rocks => pictures::ROCK,
        Tool::Item(item) => tool_icon(item.id()),
    }
}

fn supply_icon(supply: Supply) -> Icon {
    match supply {
        Supply::Stones => pictures::ROCK,
        Supply::Potatoes => pictures::POTATO,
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
    row: Vec<Place>,
    /// What is printed on the key of each action.
    keys: [String; GameAction::ALL.len()],
    /// What each tool is for.
    shop: Shop,
    family: FamilyPanel,
    /// The name of what the player has just taken in the hand.
    in_hand: HtmlElement,
    line: HtmlElement,
    line_name: HtmlElement,
    line_key: HtmlElement,
    line_text: Element,
    aim: Element,
    power: Element,
    cue: Element,
    praise: HtmlElement,
    praise_coins: Element,
    paint: HtmlElement,
    painted_until_ms: f64,
    prompt: HtmlElement,
    prompt_key: Element,
    prompt_text: Element,
    prompt_done: HtmlElement,
    threats: [Threat; MAX_THREATS],
    bearing: HtmlElement,
    hints: Element,
    sounds: Element,
    knock: Element,
}

struct House {
    root: Element,
    name: &'static str,
    left: HtmlElement,
    share: Element,
    crack: HtmlElement,
    cracking: Element,
}

/// One tool in the row, during a fight and in the window that explains the tools.
pub(super) struct Place {
    pub root: HtmlElement,
    picture: Element,
    /// Rises while the right moment comes.
    fill: HtmlElement,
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
        let paint = add_html(&root, "div", "paint")?;
        paint.set_hidden(true);
        let knock = add(&root, "div", "knock")?;
        let upper = add(&root, "div", "upper")?;
        let hints = add(&upper, "div", "hints")?;
        let top = add(&upper, "div", "top")?;
        let score = add(&top, "div", "panel score")?;
        let yours = House::new(&score, "yours", heading::YOUR_HOUSE)?;
        let theirs = House::new(&score, "theirs", heading::THEIR_HOUSE)?;
        let attacks = add(&top, "div", "attacks")?;
        let threat = || Threat::new(&attacks);
        let threats = [threat()?, threat()?, threat()?];

        let lower = add(&root, "div", "lower")?;
        let family = FamilyPanel::new(&lower)?;
        let middle = add(&lower, "div", "middle")?;
        let line = add_html(&middle, "p", "panel advice")?;
        line.set_attribute("role", "status")?;
        line.set_hidden(true);
        let line_name = add_html(&line, "b", "")?;
        let line_key = add_html(&line, "kbd", "cap")?;
        let line_text = add(&line, "span", "")?;
        let in_hand = add_html(&middle, "span", "panel in-hand")?;
        // Every place says its own name.
        in_hand.set_attribute("aria-hidden", "true")?;
        let belt = add(&middle, "div", "panel row-of-tools")?;
        let row = (0..ROW_PLACES).map(|_| Place::new(&belt, "div"));
        let row = row.collect::<Result<_, _>>()?;

        let corner = add(&lower, "div", "corner")?;
        let sounds = add(&corner, "div", "sounds")?;
        let stock = add(&corner, "div", "panel stock")?;
        let supply = |icon: Icon, name: &str| {
            let kind = add_html(&stock, "span", "supply")?;
            kind.set_attribute("aria-label", name)?;
            kind.set_hidden(true);
            pictures::icon(&kind, "icon", icon)?;
            let count = add(&kind, "b", "")?;
            Ok::<_, JsValue>((kind, count))
        };
        let carried = Supply::ALL.map(|kind| supply(supply_icon(kind), words::supply(kind)));
        let carried = carried.into_iter().collect::<Result<_, JsValue>>()?;
        let (planks, planks_count) = supply(tool_icon(PLANKS), words::PLANKS)?;
        let (purse, coins) = supply(pictures::COIN, words::COINS)?;
        purse.class_list().add_1("purse")?;
        purse.set_hidden(false);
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
        let cue = add_shape(&aim, "path", &[("class", "cue"), ("d", RING)])?;
        let power = [("class", "ring fill"), ("d", RING), ("pathLength", "100")];
        let power = add_shape(&aim, "path", &power)?;

        let praise = add_html(&root, "p", "panel praise")?;
        add_text(&praise, "b", "", words::PERFECT)?;
        pictures::icon(&praise, "icon", pictures::COIN)?;
        let praise_coins = add(&praise, "span", "")?;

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
            row,
            keys: Default::default(),
            shop: Shop::default(),
            family,
            in_hand,
            line,
            line_name,
            line_key,
            line_text,
            aim,
            power,
            cue,
            praise,
            praise_coins,
            paint,
            painted_until_ms: 0.0,
            prompt,
            prompt_key,
            prompt_text,
            prompt_done,
            threats,
            bearing,
            hints,
            sounds,
            knock,
        })
    }

    /// Where the cards for new players go.
    pub fn hints(&self) -> &Element {
        &self.hints
    }

    /// Where sounds in words go.
    pub fn sounds(&self) -> &Element {
        &self.sounds
    }

    /// Clears everything from the previous fight.
    pub fn reset(&mut self) {
        self.shown = None;
        self.earnings = Earnings::default();
        self.painted_until_ms = 0.0;
        self.root.set_hidden(true);
    }

    /// Says what each tool is for, before the first fight.
    pub fn show_shop(&mut self, shop: &Shop) {
        self.shop = shop.clone();
    }

    /// Praises the player for a block at the right moment, and says what it paid.
    pub fn praise(&self, coins: u32) -> Drawn {
        let coins = words::coins_change(coins.into());
        self.praise_coins.set_text_content(Some(&coins));
        kick(&self.praise)
    }

    /// Colours the edges of the picture for so many seconds.
    pub fn paint(&mut self, seconds: f32, now_ms: f64) {
        self.painted_until_ms = now_ms + f64::from(seconds) * 1000.0;
    }

    /// Writes the player's own keys on the display.
    pub fn show_keys(&mut self, controls: &Controls, layout: &KeyLayout) {
        self.keys = GameAction::ALL.map(|action| text::binding(controls.binding(action), layout));
        let key = text::binding(controls.binding(GameAction::Interact), layout);
        self.prompt_key.set_text_content(Some(&key));
        let key = text::binding(controls.binding(GameAction::Use), layout);
        self.line_key.set_text_content(Some(&key));
        self.family.show_keys(controls, layout);
        // The tools take their keys over the next time it is written.
        self.shown = None;
    }

    pub fn update(&mut self, view: &FightView<'_>, refusal: Option<Refusal>, now_ms: f64) -> Drawn {
        let change = self.earnings.update(view.coins, now_ms);
        self.show_change(change)?;
        self.paint.set_hidden(now_ms >= self.painted_until_ms);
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
            let count = values.planks.map(|count| count.to_string());
            self.planks_count.set_text_content(count.as_deref());
        }
        if changed(&values, shown, |v| v.carried) {
            for ((kind, count), many) in self.carried.iter().zip(values.carried) {
                kind.set_hidden(many == 0);
                count.set_text_content(Some(&many.to_string()));
            }
        }
        if changed(&values, shown, |v| v.row) {
            self.show_row(&values.row, shown.map(|s| &s.row))?;
        }
        if changed(&values, shown, |v| (v.cue, v.row.in_use())) {
            self.show_cue(values.cue, &values.row)?;
        }
        if changed(&values, shown, |v| v.leads_to) || changed(&values, shown, |v| v.row) {
            self.show_lead(values.leads_to, &values.row)?;
        }
        if changed(&values, shown, |v| v.family) {
            self.family.show(values.family, shown.map(|s| s.family))?;
        }
        if changed(&values, shown, |v| v.line) {
            self.show_line(values.line, shown.and_then(|s| s.line))?;
        }
        if changed(&values, shown, |v| v.aim) {
            self.show_aim(values.aim)?;
        }
        if changed(&values, shown, |v| (v.prompt, v.haul)) {
            self.show_prompt(values.prompt, values.haul)?;
        }
        if changed(&values, shown, |v| v.threats) {
            self.show_threats(values.threats, shown.map(|s| s.threats).unwrap_or_default())?;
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

    fn show_row(&self, now: &Row, before: Option<&Row>) -> Drawn {
        for (index, place) in self.row.iter().enumerate() {
            let (tool, old) = (now.0[index], before.map(|before| before.0[index]));
            if old != Some(tool) {
                let key = tool.and_then(|tool| self.keys.get(tool.key? as usize));
                let role = tool.and_then(|tool| role(&self.shop, tool.tool));
                place.show(tool, old.flatten(), key.map(String::as_str), role)?;
            }
        }
        let in_hand = now.in_use();
        if let Some(tool) = in_hand
            && before.and_then(Row::in_use) != in_hand
        {
            self.in_hand.set_text_content(Some(words::tool(tool)));
            kick(&self.in_hand)?;
        }
        Ok(())
    }

    /// A ring closes around the aim, and the tile of the tool fills. Both say "now" together.
    fn show_cue(&self, cue: Option<CueValue>, row: &Row) -> Drawn {
        let (state, steps) = match cue {
            None => (None, 0),
            Some(CueValue::Close(steps)) => (Some("close"), steps),
            Some(CueValue::Now) => (Some("now"), STEPS),
        };
        let mark = |element: &Element| match state {
            Some(state) => element.set_attribute("data-cue", state),
            None => element.remove_attribute("data-cue"),
        };
        mark(&self.aim)?;
        let part = f32::from(steps) / f32::from(STEPS);
        let size = CUE[0] + (CUE[1] - CUE[0]) * part;
        let around = format!("translate(50 50) scale({size}) translate(-50 -50)");
        self.cue.set_attribute("transform", &around)?;
        for (place, tool) in self.row.iter().zip(row.0) {
            if tool.is_some_and(|tool| tool.in_use) {
                mark(&place.root)?;
                scale(&place.fill, "scaleY", steps)?;
            } else {
                place.root.remove_attribute("data-cue")?;
            }
        }
        Ok(())
    }

    /// Frames what the arrow leads to.
    fn show_lead(&self, to: Option<Pick>, row: &Row) -> Drawn {
        for (place, tool) in self.row.iter().zip(row.0) {
            let leads = tool.is_some_and(|tool| to == Some(Pick::Tool(tool.tool)));
            place
                .root
                .toggle_attribute_with_force("data-leads", leads)?;
        }
        let planks = to == Some(Pick::Planks);
        self.planks
            .toggle_attribute_with_force("data-leads", planks)?;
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

    fn show_line(&self, line: Option<Line>, before: Option<Line>) -> Drawn {
        self.line.set_hidden(line.is_none());
        let Some(line) = line else { return Ok(()) };
        let name = match line {
            Line::Call(item, _) => Some(item.name()),
            Line::Down(_) | Line::Refused(_) | Line::Dances | Line::Hidden | Line::Quick(_) => None,
        };
        self.line_name.set_hidden(name.is_none());
        self.line_name.set_text_content(name);
        let ready = matches!(line, Line::Call(_, PhoneLine::ReadyToCall));
        self.line_key.set_hidden(!ready);
        self.line_text.set_text_content(Some(&words::line(line)));
        if matches!(line, Line::Down(_)) && !matches!(before, Some(Line::Down(_))) {
            kick(&self.knock)?;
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

    fn show_prompt(&self, prompt: Option<(Prompt, u8)>, haul: Option<Named>) -> Drawn {
        self.prompt.set_hidden(prompt.is_none());
        let Some((prompt, done)) = prompt else {
            return Ok(());
        };
        self.prompt_text
            .set_text_content(Some(&words::prompt(prompt, haul)));
        self.prompt
            .toggle_attribute_with_force("data-held", prompt.is_held())?;
        scale(&self.prompt_done, "scaleX", done)
    }
}

impl House {
    fn new(parent: &Element, side: &str, name: &'static str) -> Result<Self, JsValue> {
        let root = add(parent, "div", &format!("home {side}"))?;
        root.set_attribute("role", "img")?;
        pictures::icon(&root, "icon", pictures::HOME)?;
        let bar = add(&root, "div", "bar")?;
        let left = add_html(&bar, "i", "")?;
        let share = add(&root, "b", "share")?;
        let crack = add_html(&root, "span", "crack")?;
        let sign = add_svg(&crack, "", "0 0 40 40")?;
        add_shape(&sign, "path", &[("class", "n"), ("d", CRACK)])?;
        let cracking = add(&crack, "b", "")?;
        Ok(Self {
            root,
            name,
            left,
            share,
            crack,
            cracking,
        })
    }

    fn show(&self, now: HouseValues, before: Option<HouseValues>) -> Drawn {
        let width = f32::from(now.left_percent) / 100.0;
        self.left
            .style()
            .set_property("transform", &format!("scaleX({width})"))?;
        self.share
            .set_text_content(Some(&words::left(now.left_percent)));
        self.crack.set_hidden(now.cracking == 0);
        self.cracking
            .set_text_content(Some(&now.cracking.to_string()));
        self.root
            .toggle_attribute_with_force("data-low", now.is_low())?;
        let label = words::house(self.name, now);
        self.root.set_attribute("aria-label", &label)?;
        if before.is_some_and(|before| now.left_percent < before.left_percent) {
            kick(&self.root)?;
        }
        Ok(())
    }
}

impl Place {
    /// `tag` is `button` where the player can press it.
    pub fn new(parent: &Element, tag: &str) -> Result<Self, JsValue> {
        let root = add_html(parent, tag, "place")?;
        root.set_hidden(true);
        if tag == "button" {
            root.set_attribute("type", "button")?;
        } else {
            root.set_attribute("role", "img")?;
        }
        let fill = add_html(&root, "i", "fill")?;
        let picture = add(&root, "span", "picture")?;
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
            fill,
            cover,
            seconds,
            ammo,
            price,
            price_count,
            key,
        })
    }

    pub fn show(
        &self,
        values: Option<ToolValues>,
        before: Option<ToolValues>,
        key: Option<&str>,
        role: Option<Role>,
    ) -> Drawn {
        self.root.set_hidden(values.is_none());
        let Some(values) = values else { return Ok(()) };
        if before.map(|before| before.tool) != Some(values.tool) {
            self.picture.set_text_content(None);
            pictures::icon(&self.picture, "icon", picture_of(values.tool))?;
            role.map(|role| sign(&self.picture, role)).transpose()?;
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
            Readiness::Off => ("off", 0, String::new()),
        };
        self.root.set_attribute("data-state", state)?;
        self.root
            .toggle_attribute_with_force("data-in-use", values.in_use)?;
        self.seconds.set_text_content(Some(&seconds));
        let ammo = match values.readiness {
            Readiness::Off => Some(words::OFF.to_owned()),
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
