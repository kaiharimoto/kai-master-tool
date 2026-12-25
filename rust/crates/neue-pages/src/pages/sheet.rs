//! What every part of a page that measures something is drawn with: the kit, its holder and what is being typed, and the few
//! shapes the parts share. The Mapper's and the Effects app's.

use neue_core::input::desk_shortcuts::DeskAction;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, Constraints, INFINITY, Modifier, Node, measure};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use crate::parts::{self, Writing};
use crate::shell::{App, Held, keys as chord};

/// A word on its own, the one to press, and one that opens or goes.
pub(in crate::pages) const PLAIN: ActionStyle =
    ActionStyle { primary: false, toggled: None, opens: false, goes: false, disabled: false };
pub(in crate::pages) const PRIMARY: ActionStyle = ActionStyle { primary: true, ..PLAIN };
pub(in crate::pages) const OPENS: ActionStyle = ActionStyle { opens: true, ..PLAIN };
pub(in crate::pages) const GOES: ActionStyle = ActionStyle { goes: true, ..PLAIN };
pub(in crate::pages) const CHOSEN: ActionStyle = ActionStyle { toggled: Some(true), ..PLAIN };

/// Kotlin's `toInt()`: what is before the point, held to what an `Int` holds, and nothing for what is no number.
pub(in crate::pages) fn whole(x: f64) -> i32 {
    x as i32
}

/// How tall `node` is in `width` pixels.
pub(in crate::pages) fn tall(node: &Node, width: i32) -> i32 {
    measure(node, Constraints::up_to(width, INFINITY)).bounds.height
}

/// The page being drawn, or a dialog of it.
pub(in crate::pages) struct Sheet<'a, H> {
    pub kit: &'a Kit,
    pub app: &'a App,
    pub m: &'a H,
    pub writing: Option<&'a Writing>,
    pub phone: bool,
}

impl<H> Clone for Sheet<'_, H> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<H> Copy for Sheet<'_, H> {}

impl<'a, H: Held> Sheet<'a, H> {
    /// None until what the page holds is there.
    pub fn of(kit: &'a Kit, app: &'a App, writing: Option<&'a Writing>) -> Option<Self> {
        Some(Sheet { kit, app, m: app.held::<H>()?, writing, phone: app.builder.form.phone() })
    }

    pub fn px(&self, dp: f32) -> i32 {
        self.kit.px(dp)
    }

    /// Parts one under another, `gap` dp apart.
    pub fn column(&self, gap: f32, parts: Vec<Node>) -> Node {
        Node::column(self.px(gap), Bias::START, parts)
    }

    /// Side by side, in the middle of their line.
    pub fn row(&self, gap: f32, parts: Vec<Node>) -> Node {
        Node::row(self.px(gap), Bias::CENTER, parts)
    }

    /// The same, as wide as there is room for.
    pub fn line(&self, gap: f32, parts: Vec<Node>) -> Node {
        self.row(gap, parts).with(Modifier::FillMaxWidth)
    }

    /// Words that wrap (`FlowRow`), `gaps` dp apart, each in the middle of its line.
    pub fn flow(&self, gaps: (f32, f32), parts: Vec<Node>) -> Node {
        Node::flow(self.px(gaps.0), Along::Start, self.px(gaps.1), parts)
    }

    /// The same, each at the top of its line.
    pub fn flow_top(&self, gaps: (f32, f32), parts: Vec<Node>) -> Node {
        let mut flow = self.flow(gaps, parts);
        if let neue_kit::layout::Kind::Flow { across, .. } = &mut flow.kind {
            *across = Bias::START;
        }
        flow
    }

    pub fn words(&self, words: &str) -> Node {
        self.kit.words(words, false, false)
    }

    pub fn quiet(&self, words: &str) -> Node {
        self.kit.words(words, false, true)
    }

    /// Words on `lines` lines at most.
    pub fn lines(&self, words: &str, quiet: bool, lines: usize) -> Node {
        let colour = if quiet { self.kit.colors.quiet } else { self.kit.colors.ink };
        self.kit.nu_text(words, Role::Text, colour, Some(lines), TextAlign::Left)
    }

    /// Words in Medium, on `lines` lines at most.
    pub fn medium(&self, words: &str, lines: Option<usize>) -> Node {
        self.kit.nu_text(words, Role::TextMedium, self.kit.colors.ink, lines, TextAlign::Left)
    }

    /// A title on `lines` lines at most.
    pub fn title(&self, words: &str, lines: usize) -> Node {
        self.kit.nu_text(words, Role::Title, self.kit.colors.ink, Some(lines), TextAlign::Left)
    }

    pub fn label(&self, words: &str) -> Node {
        self.kit.label(words, false)
    }

    pub fn faint(&self, words: &str) -> Node {
        self.kit.label(words, true)
    }

    /// An action called `name`.
    pub fn act(&self, words: &str, style: ActionStyle, name: impl Into<String>) -> Node {
        self.kit.action(words, style).pressing(Press::new(name))
    }

    /// The same, with what it does.
    pub fn said(&self, words: &str, style: ActionStyle, name: impl Into<String>, caption: &str) -> Node {
        self.kit.action(words, style).pressing(Press::new(name).caption(caption))
    }

    /// The same, not to be pressed for `why` when there is one.
    pub fn unless(&self, words: &str, style: ActionStyle, name: &str, why: Option<&str>) -> Node {
        let style = ActionStyle { disabled: why.is_some(), ..style };
        self.kit.action(words, style).pressing(Press::new(name).unless(why.is_some(), why))
    }

    /// With its words at the edge.
    pub fn flush(&self, node: Node) -> Node {
        node.outside(vec![self.kit.flush_start()])
    }

    /// `Choice.menu`: the value of `what`, the rest a press away.
    pub fn choice_menu(&self, value: &str, name: &str, what: &str, size: Modifier) -> Node {
        let press = Press::new(name).caption(format!("Choose the {what}"));
        let says = Modifier::Describes(what.to_string());
        self.kit.choice_menu(value).outside(vec![size, says, Modifier::Press(press)])
    }

    /// `Choice.row`: every option in its place, each called `prefix` and its place.
    pub fn choice_row(&self, chosen: Option<usize>, options: &[&str], prefix: &str) -> Node {
        let one = |(i, words): (usize, &&str)| {
            let on = Some(i) == chosen;
            self.kit.chosen_word(words, on, on).pressing(Press::new(format!("{prefix}{i}")))
        };
        Node::row(0, Bias::CENTER, options.iter().enumerate().map(one).collect())
    }

    /// The keys of `actions` in one, where there are keys (`KeyCap`).
    pub fn cap(&self, actions: &[DeskAction]) -> Option<Node> {
        let keys: Vec<String> = actions.iter().filter_map(|action| chord(*action)).collect();
        (!self.phone && self.kit.has_keys() && !keys.is_empty()).then(|| self.kit.keys(&keys.join(" ")))
    }

    /// `Amount`: a value stepped by its two signs, each called `name` and its sign; the signs off at the ends.
    pub fn amount(&self, shown: &str, name: &str, what: &str, (least, most): (bool, bool), count: bool) -> Node {
        let says = if count {
            ["Remove one".to_string(), "Add one".to_string(), "None to remove".into(), "No more allowed".into()]
        } else {
            [format!("Less {what}"), format!("More {what}"), "At the least".into(), "At the most".into()]
        };
        let sign = |sign: &str, end: &str, off: bool, i: usize| {
            let press = Press::labelled(format!("{name}{end}"), says[i].clone()).unless(off, Some(&says[i + 2]));
            self.kit.glyph(sign, off, false).pressing(press)
        };
        let value = self.kit.words_line(shown, false, TextAlign::Center);
        let value = if count {
            value.with(Modifier::WidthIn(self.px(tokens().grid.line as f32), INFINITY))
        } else {
            Node::stack((Bias::CENTER, Bias::CENTER), vec![value])
                .with(Modifier::WidthIn(self.px(40.0), INFINITY))
                .with(Modifier::HeightIn(self.kit.line(), INFINITY))
        };
        let row = Node::row(0, Bias::CENTER, vec![sign("\u{2212}", "-", least, 0), value, sign("+", "+", most, 1)]);
        // A count is its own words; the other says what it sets.
        if count { row } else { row.outside(vec![Modifier::Describes(what.to_string())]) }
    }

    /// A field called `name`, saying `kept` until it is written in.
    pub fn field(&self, name: &str, kept: &str, label: Option<&str>, placeholder: &str, width: Modifier) -> Node {
        let (said, caret) = parts::written(self.writing, name, kept);
        let field = self.kit.field_typed(said, label, placeholder, caret, None);
        field.outside(vec![width, Modifier::Press(Press::field(name))]).named(name)
    }

    /// The same, as low as a line of words (`Field(dense = true)`).
    pub fn dense(&self, name: &str, kept: &str, placeholder: &str) -> Node {
        let (said, caret) = parts::written(self.writing, name, kept);
        self.kit.dense_typed(said, placeholder, caret).outside(vec![Modifier::Press(Press::field(name))]).named(name)
    }

    /// Padded, `across` and `down` dp.
    pub fn padded(&self, node: Node, across: f32, down: f32) -> Node {
        let (across, down) = (self.px(across), self.px(down));
        node.outside(vec![Modifier::FillMaxWidth, Modifier::Padding(across, down, across, down)])
    }

    /// `node` scrolled in a pane of its own, called `name`.
    pub fn scrolled(&self, node: Node, name: &str) -> Node {
        let reach = Modifier::VerticalScrolled(self.px(30.0), self.app.scrolled(name));
        node.outside(vec![Modifier::FillMaxHeight, reach]).named(name)
    }

    /// Paper `high` dp high (`Space(height = …)`).
    pub fn gap(&self, high: f32) -> Node {
        Node::space().with(Modifier::HeightIn(self.px(high), INFINITY))
    }

    /// A card's name, or what stands for it.
    pub fn name(&self, id: i32) -> String {
        crate::mapper::runs::name(self.app, id)
    }

    /// Several cards', joined.
    pub fn names(&self, ids: &[i32]) -> String {
        ids.iter().map(|id| self.name(*id)).collect::<Vec<_>>().join(" + ")
    }
}
