//! Neue UI's components (`app/table/.../neue/kit/`, `docs/neue-ui/NEUE-UI.md` §6): words where Master UI drew boxes.
//! Nothing here draws a box, a line, a fill or an icon; a state is a word's weight (medium for "this one") or its tone
//! (quiet for off, not chosen, disabled). Each function builds the node tree its Kotlin namesake lays out, modifier for
//! modifier, so the Rust kit's page stands where Compose's does.

use std::sync::LazyLock;

use skia_safe::textlayout::TextAlign;

use crate::fonts::Fonts;
use crate::grounds::Ground;
use crate::layout::{Bias, Constraints, INFINITY, Modifier, Node, kotlin_round, measure};
use crate::letters;
use crate::press::Press;
use crate::reader::{Is, What};
use crate::text::{Caret, Raster, Span, Words};
use crate::tokens::{Colors, TypeRole, tokens};

/// A control's words and the room either side of them: two units on the desk.
const WORD_PAD: f32 = 8.0;
/// A line on the desk.
pub const LINE: f32 = 24.0;
/// A line to a finger.
const TOUCH_LINE: f32 = 48.0;
/// A field's line on the desk.
const FIELD_LINE: f32 = 28.0;
/// A menu's words stand this far in from its edge.
const MENU_INSET: f32 = 16.0;
/// The narrowest a menu is.
pub const MENU_MIN: f32 = 176.0;

/// The kit as a page draws it: the fonts, the look's colours, the density and the raster settings.
#[derive(Clone)]
pub struct Kit {
    /// The fonts.
    pub fonts: Fonts,
    /// The look's colours.
    pub colors: Colors,
    /// Pixels a dp.
    pub density: f32,
    /// How glyphs are rasterised.
    pub raster: Raster,
    /// Whether a finger is what it is used with (`LocalTouchFirst`): a control's line is then two lines high, and an
    /// action at least as wide.
    pub touch: bool,
    /// Whether a finger's device has a keyboard too (`NeueState.hardwareKeyboard`).
    pub keyboard: bool,
    /// How many times their size words are set (`Density.fontScale`): a tablet's are a little larger, and Settings' own.
    pub text_scale: f32,
    /// Whether larger letters follow Android's table, where large ones grow less ([`letters`]), or are multiplied.
    pub curved: bool,
    /// The words an input method is making at the caret, wherever that is: drawn there underlined, in place of what is chosen, and not
    /// yet what the field says.
    pub making: Option<String>,
}

/// The type role a piece of words is set in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// Label, 12 over 16, medium.
    Label,
    /// Text, 14 over 20.
    Text,
    /// Text, medium.
    TextMedium,
    /// Title, 20 over 28.
    Title,
    /// Code, 14 over 20 in the code family (`NuType.code`): content's, never chrome's own words.
    Code,
    /// Code, 12 over 16, medium: at the head of a reply.
    CodeByline,
}

/// `NuType.code`: a size and its line height as Kotlin multiplies them out.
static CODE: LazyLock<TypeRole> = LazyLock::new(|| TypeRole {
    font: crate::fonts::MONO.to_string(),
    weight: 400,
    size: 14.0,
    line_height: 14.0 * 1.43,
    letter_spacing_thousandths_of_em: 0.0,
});

static CODE_BYLINE: LazyLock<TypeRole> = LazyLock::new(|| TypeRole {
    font: crate::fonts::MONO_MEDIUM.to_string(),
    weight: 500,
    size: 12.0,
    line_height: 16.0,
    letter_spacing_thousandths_of_em: 0.0,
});

impl Role {
    fn of(self) -> &'static TypeRole {
        let types = &tokens().types;
        match self {
            Role::Label => &types.label,
            Role::Text => &types.text,
            Role::TextMedium => &types.text_medium,
            Role::Title => &types.title,
            Role::Code => &CODE,
            Role::CodeByline => &CODE_BYLINE,
        }
    }
}

/// How an action shows itself (`Action`'s parameters).
#[derive(Debug, Clone, Copy, Default)]
// Kotlin's own parameters, one for one, so a call reads as its Kotlin does.
#[allow(clippy::struct_excessive_bools)]
pub struct ActionStyle {
    /// The one to press: medium, last on its line.
    pub primary: bool,
    /// A word that stays on: some for on or off, none for an ordinary action.
    pub toggled: Option<bool>,
    /// It asks before it acts: `…`.
    pub opens: bool,
    /// It goes somewhere else: ` →`.
    pub goes: bool,
    /// Whether it can be pressed now.
    pub disabled: bool,
}

/// An entry of a menu (`MenuEntry`).
#[derive(Debug, Clone, Default)]
pub struct MenuEntry {
    /// Its words.
    pub label: String,
    /// What else does it, in Label quiet on the right.
    pub hint: Option<String>,
    /// Whether it can be chosen now.
    pub disabled: bool,
    /// Half a line of room before it.
    pub separator_before: bool,
    /// The one chosen, in medium.
    pub chosen: bool,
}

/// The words an action shows: `…` when it asks first, ` →` when it goes, never twice (`actionWords`).
pub fn action_words(label: &str, opens: bool, goes: bool) -> String {
    let mut words = label.to_string();
    if opens && !words.ends_with('\u{2026}') && !words.ends_with("...") {
        words.push('\u{2026}');
    }
    if goes && !words.ends_with('\u{2192}') {
        words.push_str(" \u{2192}");
    }
    words
}

/// The least of a menu's hint worth showing, in dp: under it there are two letters and an ellipsis.
const HINT_LEAST: f32 = 40.0;

/// Letters larger than this many times their size are set down to be whole where they would be cut ([`Words::least`]).
const LARGE: f32 = 1.3;

impl Kit {
    /// Whether what `other` makes looks as what this one makes. The words that are being made at the caret are the page's, not the kit's.
    pub fn is_as(&self, other: &Self) -> bool {
        let Kit { fonts, colors, density, raster, touch, keyboard, text_scale, curved, making: _ } = self;
        fonts.is_widened() == other.fonts.is_widened()
            && colors == &other.colors
            && density.to_bits() == other.density.to_bits()
            && raster == &other.raster
            && (*touch, *keyboard, *curved) == (other.touch, other.keyboard, other.curved)
            && text_scale.to_bits() == other.text_scale.to_bits()
    }

    /// The kit in a look, at a density, with Compose's raster settings for this system.
    pub fn new(fonts: Fonts, colors: Colors, density: f32) -> Self {
        Kit {
            fonts,
            colors,
            density,
            raster: Raster::compose(),
            touch: false,
            keyboard: false,
            text_scale: 1.0,
            curved: cfg!(target_os = "android"),
            making: None,
        }
    }

    /// The same kit for words somebody else wrote ([`Fonts::widened`]).
    #[must_use]
    pub fn for_words(mut self) -> Self {
        self.fonts = self.fonts.widened();
        self
    }

    /// The same kit for a finger, or for a mouse.
    #[must_use]
    pub fn for_touch(mut self, touch: bool) -> Self {
        self.touch = touch;
        self
    }

    /// The same kit for a finger's device that has a keyboard, or has none.
    #[must_use]
    pub fn with_keyboard(mut self, there: bool) -> Self {
        self.keyboard = there;
        self
    }

    /// Whether there are keys to press, and so to name (`LocalHardwareKeyboard`).
    pub fn has_keys(&self) -> bool {
        !self.touch || self.keyboard
    }

    /// The same kit with its words set `scale` times their size.
    #[must_use]
    pub fn with_text(mut self, scale: f32) -> Self {
        self.text_scale = scale;
        self
    }

    /// The same kit with its letters no larger than lets `words`, each in Label, stand side by side in `room` pixels: a place
    /// that cannot grow is better read small than cut (`fittedLetters`); never under `least` of the kit's own size.
    #[must_use]
    pub fn fitted(&self, words: &[&str], room: i32, least: f32) -> Self {
        let wide: i32 = words.iter().map(|w| self.width_of(w, Role::Label)).sum();
        if wide <= room {
            return self.clone();
        }
        let asked = self.text_scale;
        self.clone().with_text((asked * room as f32 / wide as f32).clamp(least.min(asked), asked))
    }

    /// `sp` in dp, as letters are now (`TextUnit.toDp`).
    pub fn letters(&self, sp: f32) -> f32 {
        if self.curved { letters::dp(sp, self.text_scale) } else { sp * self.text_scale }
    }

    /// Pixels an sp for words in `role`: a line's height keeps its share of its letters'.
    pub fn sp(&self, role: Role) -> f32 {
        if !self.curved {
            return self.density * self.text_scale;
        }
        let size = role.of().size;
        self.density * self.letters(size) / size
    }

    /// How tall a line in `role` stands, in pixels.
    pub fn tall(&self, role: Role) -> f32 {
        self.sp(role) * role.of().line_height
    }

    /// A length in dp as whole pixels, as `Dp.roundToPx`.
    pub fn px(&self, dp: f32) -> i32 {
        kotlin_round(dp * self.density)
    }

    /// A control's line (`lineHeight()`): 24 dp on the desk, 48 to a finger.
    pub fn line(&self) -> i32 {
        self.px(if self.touch { TOUCH_LINE } else { LINE })
    }

    fn pad(&self) -> i32 {
        self.px(WORD_PAD)
    }

    /// How far a word control's words stand in from its edge.
    #[must_use]
    pub fn flush_pad(&self) -> i32 {
        self.pad()
    }

    /// `flushStart()`: a word control that starts a line, its words at the edge.
    pub fn flush_start(&self) -> Modifier {
        Modifier::FlushStart(self.pad())
    }

    /// Words in a role and a colour, laid out as `NuText` lays them: `max_lines` of them, ending in an ellipsis past it.
    pub fn nu_text(
        &self,
        text: &str,
        role: Role,
        colour: skia_safe::Color,
        max_lines: Option<usize>,
        align: TextAlign,
    ) -> Node {
        Node::text(Words {
            fonts: self.fonts.clone(),
            role: role.of().clone(),
            colour,
            density: self.sp(role),
            raster: self.raster,
            text: text.to_string(),
            align,
            max_lines,
            composing: None,
            struck: false,
            first: 0,
            caret: None,
            chosen: None,
            field: false,
            least: self.large().then_some(self.density),
            spans: Vec::new(),
        })
    }

    /// How large words in `role` are set, in pixels.
    pub fn size_of(&self, role: Role) -> f32 {
        role.of().size * self.sp(role)
    }

    /// Words with runs of them set another way or pressed (`AnnotatedString`), wrapping.
    pub fn runs(&self, text: &str, spans: Vec<Span>, role: Role, quiet: bool, align: TextAlign) -> Node {
        let colour = if quiet { self.colors.quiet } else { self.colors.ink };
        let mut node = self.nu_text(text, role, colour, None, align);
        if let crate::layout::Kind::Text(words) = &mut node.kind {
            words.spans = spans;
        }
        node
    }

    /// Code (`NuType.code`), which is content: Text's size in its own face, 1.43 of it from line to line.
    pub fn code(&self, text: &str) -> Node {
        let mut node = self.nu_text(text, Role::Text, self.colors.ink, None, TextAlign::Left);
        if let crate::layout::Kind::Text(words) = &mut node.kind {
            words.role.font = crate::fonts::MONO.into();
            words.role.line_height = words.role.size * 1.43;
        }
        node
    }

    /// `text` in a role in ink on one line, built but not laid out: a drawing's own words, such as a chart's numbers.
    pub fn paragraph(&self, text: &str, role: Role) -> skia_safe::textlayout::Paragraph {
        let node = self.nu_text(text, role, self.colors.ink, Some(1), TextAlign::Left);
        let crate::layout::Kind::Text(words) = &node.kind else { unreachable!("nu_text is words") };
        words.paragraph()
    }

    /// The width `text` takes in a role, in whole pixels (`NuType.widthOf`, measured as `NuWidths` measures it).
    pub fn width_of(&self, text: &str, role: Role) -> i32 {
        let mut paragraph = Words {
            fonts: self.fonts.clone(),
            role: role.of().clone(),
            colour: self.colors.ink,
            density: self.sp(role),
            raster: self.raster,
            text: text.to_string(),
            align: TextAlign::Left,
            max_lines: Some(1),
            composing: None,
            struck: false,
            first: 0,
            caret: None,
            chosen: None,
            field: false,
            least: None,
            spans: Vec::new(),
        }
        .paragraph();
        paragraph.layout(f32::INFINITY);
        crate::text::asked(&paragraph) as i32
    }

    /// Whether letters are so large that what was laid out for them at their own size may not hold them.
    pub fn large(&self) -> bool {
        self.text_scale > LARGE
    }

    /// Words to choose from or to press, `space` pixels apart on one line, each centred on it; with large letters those that do
    /// not fit go on to another.
    pub fn across(&self, space: i32, children: Vec<Node>) -> Node {
        if self.large() {
            Node::flow_across(space, crate::layout::Bias::CENTER, 0, children)
        } else {
            Node::row(space, crate::layout::Bias::CENTER, children)
        }
    }

    /// Text (14/20): everything read. `medium` is "this one"; `quiet` is off, not chosen, a placeholder.
    pub fn words(&self, text: &str, medium: bool, quiet: bool) -> Node {
        let role = if medium { Role::TextMedium } else { Role::Text };
        let colour = if quiet { self.colors.quiet } else { self.colors.ink };
        self.nu_text(text, role, colour, None, TextAlign::Left)
    }

    /// Words on one line.
    pub fn words_line(&self, text: &str, quiet: bool, align: TextAlign) -> Node {
        let colour = if quiet { self.colors.quiet } else { self.colors.ink };
        self.nu_text(text, Role::Text, colour, Some(1), align)
    }

    /// Label (12/16 medium): what names. Never capitals.
    pub fn label(&self, text: &str, quiet: bool) -> Node {
        let colour = if quiet { self.colors.quiet } else { self.colors.ink };
        self.nu_text(text, Role::Label, colour, Some(1), TextAlign::Left)
    }

    /// A Label in ink over what it names, a stop of its own to a reader that goes by headings.
    pub fn section(&self, text: &str) -> Node {
        self.label(text, false).is(Is::a(What::Heading))
    }

    /// Title (20/28): a page's subject, a dialog's title, one figure.
    pub fn title(&self, text: &str, quiet: bool) -> Node {
        let colour = if quiet { self.colors.quiet } else { self.colors.ink };
        self.nu_text(text, Role::Title, colour, Some(1), TextAlign::Left).is(Is::a(What::Heading))
    }

    /// A figure with what it is: its label above, quiet, its value in Text.
    pub fn figure(&self, label: &str, value: &str) -> Node {
        Node::column(0, Bias::START, vec![self.label(label, true), self.words_line(value, false, TextAlign::Left)])
    }

    /// A key's name beside the action it presses, in Label quiet.
    pub fn keys(&self, text: &str) -> Node {
        self.label(text, true)
    }

    /// Progress and busy, in words and a figure.
    pub fn working(&self, words: &str, figure: Option<&str>) -> Node {
        let mut children = vec![self.label(words, false)];
        if let Some(figure) = figure {
            children.push(self.words_line(figure, false, TextAlign::Left));
        }
        Node::row(self.pad(), Bias::CENTER, children)
    }

    /// An action: a verb in Text, the one to press in medium; `…` when it asks first and ` →` when it goes, drawn apart
    /// from its name; quiet when it cannot be pressed.
    pub fn action(&self, label: &str, style: ActionStyle) -> Node {
        let tail = action_words(label, style.opens, style.goes)[label.len()..].to_string();
        let medium = style.primary || style.toggled == Some(true);
        let role = if medium { Role::TextMedium } else { Role::Text };
        let tone = if style.disabled || style.toggled == Some(false) { self.colors.quiet } else { self.colors.ink };
        let reserve = if style.toggled.is_some() { self.width_of(label, Role::TextMedium) } else { 0 };
        let mut words = vec![
            self.nu_text(label, role, tone, Some(1), TextAlign::Center).with(Modifier::WidthIn(reserve, INFINITY)),
        ];
        if !tail.is_empty() {
            // The tail is drawn and never read (`clearAndSetSemantics {}`): the action is its words.
            words.push(self.nu_text(&tail, role, tone, Some(1), TextAlign::Left).with(Modifier::Silent));
        }
        let mut action = Node::stack((Bias::CENTER, Bias::CENTER), vec![Node::row(0, Bias::CENTER, words)])
            .with(Modifier::HeightIn(self.line(), INFINITY));
        if self.touch {
            action = action.with(Modifier::WidthIn(self.line(), INFINITY));
        }
        let action = action.with(Modifier::Padding(self.pad(), 0, self.pad(), 0));
        // An ordinary one is a button as anything to press is.
        match (style.toggled, style.opens) {
            (Some(on), _) => action.is(Is::a(What::Switch).on(on)),
            (None, true) => action.is(Is::a(What::Opens)),
            (None, false) => action,
        }
    }

    /// A glyph that is type, standing alone where a word would be absurd: `← ↑ → ↓ × ‹ ›`, in a target at least a
    /// line square.
    pub fn glyph(&self, glyph: &str, disabled: bool, toggled: bool) -> Node {
        let role = if toggled { Role::TextMedium } else { Role::Text };
        let colour = if disabled { self.colors.quiet } else { self.colors.ink };
        Node::stack((Bias::CENTER, Bias::CENTER), vec![self.nu_text(glyph, role, colour, Some(1), TextAlign::Left)])
            .with(Modifier::HeightIn(self.line(), INFINITY))
            .with(Modifier::WidthIn(self.line(), INFINITY))
    }

    /// One option of a row of choices, or a word that stays on: its words centred in their medium width, so choosing
    /// never shifts its neighbours.
    pub fn chosen_word(&self, words: &str, chosen: bool, ink: bool) -> Node {
        let role = if chosen { Role::TextMedium } else { Role::Text };
        let colour = if ink { self.colors.ink } else { self.colors.quiet };
        let reserve = self.width_of(words, Role::TextMedium);
        Node::stack(
            (Bias::CENTER, Bias::CENTER),
            vec![
                self.nu_text(words, role, colour, Some(1), TextAlign::Center)
                    .with(Modifier::WidthIn(reserve, INFINITY)),
            ],
        )
        .with(Modifier::HeightIn(self.line(), INFINITY))
        .with(Modifier::Padding(self.pad(), 0, self.pad(), 0))
        .is(Is::a(What::Choice).on(chosen))
    }

    /// Every option in view and in its place: the chosen one in medium ink, the rest in quiet (`Choice.row`).
    pub fn choice_row(&self, chosen: usize, options: &[&str]) -> Node {
        let words = options.iter().enumerate().map(|(i, option)| self.chosen_word(option, i == chosen, i == chosen));
        Node::row(0, Bias::CENTER, words.collect())
    }

    /// The chosen value with `…`, the rest a press away (`Choice.menu`).
    pub fn choice_menu(&self, value: &str) -> Node {
        Node::stack(
            (Bias::START, Bias::CENTER),
            vec![self.words_line(&format!("{value}\u{2026}"), false, TextAlign::Left)],
        )
        .with(Modifier::HeightIn(self.line(), INFINITY))
        .is(Is::a(What::Opens).called(value))
    }

    /// A switch: `On` and `Off` side by side, the one in force in medium ink; or, as a `bar`, its name alone, medium
    /// ink when on (`Toggle`).
    pub fn toggle(&self, on: bool, name: &str, bar: bool) -> Node {
        if bar {
            return self.chosen_word(name, on, on).is(Is::a(What::Switch).on(on));
        }
        let words =
            [(true, "On"), (false, "Off")].map(|(state, word)| self.chosen_word(word, state == on, state == on));
        Node::row(0, Bias::CENTER, words.into()).with(Modifier::HeightIn(self.line(), INFINITY))
    }

    /// An amount between two ends, stepped by `−` and `+` with its value between them (`Amount` of a float).
    pub fn amount(&self, shown: &str, at_least: bool, at_most: bool) -> Node {
        let value = Node::stack((Bias::CENTER, Bias::CENTER), vec![self.words_line(shown, false, TextAlign::Center)])
            .with(Modifier::WidthIn(self.px(40.0), INFINITY))
            .with(Modifier::HeightIn(self.line(), INFINITY))
            .weighted(1.0, false);
        Node::row(
            0,
            Bias::CENTER,
            vec![self.glyph("\u{2212}", at_least, false), value, self.glyph("+", at_most, false)],
        )
    }

    /// A count of copies, stepped by `−` and `+` (`Amount` of an int).
    pub fn count(&self, count: i32, min: i32, max: i32) -> Node {
        let value = self
            .words_line(&count.to_string(), false, TextAlign::Center)
            .with(Modifier::WidthIn(self.px(LINE), INFINITY));
        Node::row(
            0,
            Bias::CENTER,
            vec![self.glyph("\u{2212}", count <= min, false), value, self.glyph("+", count >= max, false)],
        )
    }

    /// A field: its label above, then its line with the value, or the placeholder in quiet while it is empty (`Field`).
    pub fn field(&self, value: &str, label: Option<&str>, placeholder: &str) -> Node {
        self.field_on(value, label, placeholder, self.field_line())
    }

    /// A field's line: 28 dp on the desk, a control's line to a finger.
    fn field_line(&self) -> f32 {
        if self.touch { TOUCH_LINE } else { FIELD_LINE }
    }

    /// A dense field's line: a line on the desk, and no lower to a finger than any other control (B1053).
    fn dense_line(&self) -> f32 {
        if self.touch { TOUCH_LINE } else { LINE }
    }

    /// A field with the keys, or without: with them its caret stands at `caret`, and what an input method is composing is
    /// underlined; without them (`caret` none) it is [`Kit::field`] exactly.
    pub fn field_typed(
        &self,
        value: &str,
        label: Option<&str>,
        placeholder: &str,
        caret: Option<Caret>,
        composing: Option<(usize, usize)>,
    ) -> Node {
        let mut field = self.field_in(value, label, placeholder, (self.field_line(), Role::Text), caret.is_some());
        if caret.is_some() {
            self.set_typing(&mut field, value, composing, caret);
        }
        field
    }

    /// A field that holds a secret (`Field(secret = true)`): a dot for each letter as Compose counts them, or the letters
    /// themselves while they are `shown`. Whatever reads the page has the dots either way.
    pub fn secret_typed(&self, value: &str, shown: bool, placeholder: &str, caret: Option<Caret>) -> Node {
        const DOT: &str = "\u{2022}";
        let dots = |of: &str| DOT.repeat(of.encode_utf16().count());
        let own = if shown { value.to_string() } else { dots(value) };
        let place = |at: usize| if shown { at } else { dots(&value[..at]).len() };
        let caret = caret.map(|Caret { at, from }| Caret { at: place(at), from: place(from) });
        let mut field = self.field_typed(&own, None, placeholder, caret, None);
        if shown {
            field.reads_as(&dots(value));
        }
        field.outside(vec![Modifier::HoldsKey(value.to_string())])
    }

    /// Words of Text in quiet with a line through them.
    pub fn struck(&self, text: &str) -> Node {
        let mut words = self.nu_text(text, Role::Text, self.colors.quiet, None, TextAlign::Left);
        if let crate::layout::Kind::Text(own) = &mut words.kind {
            own.struck = true;
        }
        words
    }

    /// The words of a field of many lines (`BasicTextField`), in Text ink, with its caret while it has the keys and what an
    /// input method is composing underlined.
    pub fn typed(&self, value: &str, caret: Option<Caret>, composing: Option<(usize, usize)>) -> Node {
        self.typed_as(value, Role::Text, caret, composing)
    }

    /// The same in a field that breaks its lines, which is no taller while it is empty.
    pub fn typed_lines(&self, value: &str, caret: Option<Caret>) -> Node {
        let mut words = self.typed(value, caret, None);
        if let crate::layout::Kind::Text(words) = &mut words.kind {
            words.field = false;
        }
        // Empty, it is a line of its role to the nearest pixel, where other words that say nothing let the half go.
        let line = (tokens().types.text.line_height * self.sp(Role::Text)).round() as i32;
        words.with(Modifier::HeightIn(line, INFINITY))
    }

    /// The part of a long field of many lines that is laid out, `value`, which begins at the byte `first` of what the field says:
    /// the caret and what is chosen are given in the whole of it, and drawn as far as they are in the part.
    pub fn typed_part(&self, value: &str, first: usize, caret: Option<Caret>) -> Node {
        let within = |at: usize| at.saturating_sub(first).min(value.len());
        let inside = |caret: &Caret| (first..=first + value.len()).contains(&caret.at);
        let caret = caret.filter(|caret| inside(caret) || caret.chosen().is_some());
        let mut words = self.nu_text(value, Role::Text, self.colors.ink, None, TextAlign::Left);
        let drawn = caret.map(|caret| Caret { at: within(caret.at), from: within(caret.from) });
        // Made at the caret, and so only in the part it is in.
        let making = self.making.as_deref().filter(|_| caret.as_ref().is_some_and(inside));
        set_typing(&mut words, value, None, drawn.map(|caret| (caret, self.colors)), making);
        if let crate::layout::Kind::Text(own) = &mut words.kind {
            own.first = u32::try_from(first).unwrap_or(u32::MAX);
            own.caret = own.caret.filter(|_| caret.as_ref().is_some_and(inside));
        }
        words
    }

    /// The same in another role: a name written where it stands, in the page's own voice.
    pub fn typed_as(&self, value: &str, role: Role, caret: Option<Caret>, composing: Option<(usize, usize)>) -> Node {
        let mut words = self.nu_text(value, role, self.colors.ink, None, TextAlign::Left);
        self.set_typing(&mut words, value, composing, caret);
        words
    }

    /// [`Kit::dense_field`] with the keys, or without: with them its caret stands at `caret`.
    pub fn dense_typed(&self, value: &str, placeholder: &str, caret: Option<Caret>) -> Node {
        let mut field = self.field_in(value, None, placeholder, (self.dense_line(), Role::Text), caret.is_some());
        if caret.is_some() {
            self.set_typing(&mut field, value, None, caret);
        }
        field
    }

    /// A dense field (`Field(dense = true)`): on a line, not a field's line.
    pub fn dense_field(&self, value: &str, placeholder: &str) -> Node {
        self.field_on(value, None, placeholder, self.dense_line())
    }

    /// The words of a field of one line where a page draws its own (`BasicTextField` with `singleLine`): no taller than they
    /// are, `placeholder` over them, their caret at `caret` while it has the keys.
    pub fn bare_typed(&self, value: &str, placeholder: &str, caret: Option<Caret>) -> Node {
        let mut own = self.nu_text(value, Role::Text, self.colors.ink, Some(1), TextAlign::Left);
        self.set_typing(&mut own, value, None, caret);
        let own = own.outside(vec![Modifier::FillMaxWidth, Modifier::Editable(value.to_string()), Modifier::Silent]);
        let mut inside = Vec::new();
        if !placeholder.is_empty() && (caret.is_none() || self.making.is_none()) {
            inside.push(self.nu_text(placeholder, Role::Text, self.colors.quiet, Some(1), TextAlign::Left));
        }
        inside.push(own);
        let field = Node::stack((Bias::START, Bias::START), inside);
        // Its name to a reader, also once there are words in place of the placeholder's.
        if placeholder.is_empty() { field } else { field.is(Is::a(What::Field).called(placeholder)) }
    }

    fn field_on(&self, value: &str, label: Option<&str>, placeholder: &str, line: f32) -> Node {
        self.field_in(value, label, placeholder, (line, Role::Text), false)
    }

    /// A field written in Title (`Field(textStyle = title)`), with its caret while it has the keys.
    pub fn title_field(&self, value: &str, placeholder: &str, caret: Option<Caret>) -> Node {
        let mut field = self.field_in(value, None, placeholder, (self.field_line(), Role::Title), caret.is_some());
        if caret.is_some() {
            self.set_typing(&mut field, value, None, caret);
        }
        field
    }

    /// `typed`: it has the keys, so words being made stand in it.
    fn field_in(
        &self,
        value: &str,
        label: Option<&str>,
        placeholder: &str,
        (line, role): (f32, Role),
        typed: bool,
    ) -> Node {
        let height = self.px(line);
        let mut inside = Vec::new();
        if value.is_empty() && !placeholder.is_empty() && (!typed || self.making.is_none()) {
            inside.push(self.nu_text(placeholder, role, self.colors.quiet, Some(1), TextAlign::Left));
        }
        // The text field: as wide as the line, its words at its start, and the line at least a field high. It is read as
        // its value, never as words drawn.
        let mut own = self.nu_text(value, role, self.colors.ink, Some(1), TextAlign::Left);
        set_typing(&mut own, value, None, None, None);
        let start = if crate::text::from_the_right(value) { Bias::END } else { Bias::START };
        let text = Node::stack((start, Bias::CENTER), vec![own])
            .with(Modifier::FillMaxWidth)
            .with(Modifier::HeightIn(height, INFINITY))
            .outside(vec![Modifier::FillMaxWidth, Modifier::Editable(value.to_string()), Modifier::Silent]);
        inside.push(text);
        let line = Node::stack((Bias::START, Bias::CENTER), inside).with(Modifier::HeightIn(height, INFINITY));
        let field = match label {
            Some(label) => {
                Node::column(0, Bias::START, vec![self.label(label, false), line.outside(vec![Modifier::FillMaxWidth])])
            }
            None => line,
        };
        // What it is for, to a reader, also once there are words in place of the placeholder's.
        match label.unwrap_or(placeholder) {
            "" => field,
            name => field.is(Is::a(What::Field).called(name)),
        }
    }

    fn set_typing(&self, node: &mut Node, value: &str, composing: Option<(usize, usize)>, caret: Option<Caret>) {
        set_typing(node, value, composing, caret.map(|caret| (caret, self.colors)), self.making.as_deref());
    }

    /// A tag: its words in their medium width, medium ink when chosen, and a count beside them (`Tag`).
    pub fn tag(&self, text: &str, selected: bool, count: Option<&str>) -> Node {
        let role = if selected { Role::TextMedium } else { Role::Text };
        let colour = if selected { self.colors.ink } else { self.colors.quiet };
        let reserve = self.width_of(text, Role::TextMedium);
        let mut children =
            vec![self.nu_text(text, role, colour, Some(1), TextAlign::Left).with(Modifier::WidthIn(reserve, INFINITY))];
        if let Some(count) = count {
            children.push(self.label(count, true));
        }
        Node::row(self.px(4.0), Bias::CENTER, children)
            .with(Modifier::HeightIn(self.line(), INFINITY))
            .with(Modifier::Padding(self.pad(), 0, self.pad(), 0))
            .is(Is::a(What::Choice).on(selected))
    }

    /// A row of a menu: its words, and a hint on the right (`MenuRow`).
    pub fn menu_row(&self, entry: &MenuEntry) -> Node {
        let role = if entry.chosen { Role::TextMedium } else { Role::Text };
        let colour = if entry.disabled { self.colors.quiet } else { self.colors.ink };
        let row = match entry.hint.clone() {
            None => {
                let name = self.nu_text(&entry.label, role, colour, Some(1), TextAlign::Left);
                Node::row(0, Bias::CENTER, vec![name.weighted(1.0, true)])
            }
            Some(hint) => {
                // Where there is no room for both, the hint gives way and not the name (B532).
                let (named, hinted) = (self.width_of(&entry.label, role), self.width_of(&hint, Role::Label));
                let (gap, least) = (self.px(16.0), self.px(HINT_LEAST).min(hinted));
                let (kit, label) = (self.clone(), entry.label.clone());
                Node::build((Bias::START, Bias::CENTER), move |within| {
                    let left = (within.max_width - gap - named).max(0);
                    let name = kit.nu_text(&label, role, colour, Some(1), TextAlign::Left);
                    let mut children = vec![name.weighted(1.0, true)];
                    if left >= least {
                        children.push(kit.label(&hint, true).outside(vec![Modifier::WidthIn(0, left)]));
                    }
                    // As tall as the row, so that a word is centred once and rounded once.
                    Node::row(gap, Bias::CENTER, children)
                        .with(Modifier::FillMaxWidth)
                        .with(Modifier::HeightIn(kit.line(), INFINITY))
                })
            }
        };
        row.with(Modifier::FillMaxWidth)
            .with(Modifier::HeightIn(self.line(), INFINITY))
            .with(Modifier::Padding(self.pad(), 0, self.pad(), 0))
            .is(if entry.chosen { Is::a(What::MenuItem).on(true) } else { Is::a(What::MenuItem) })
    }

    /// A menu on a ground: its rows, half a line apart where a separator stands (`Menu`). `inside` is the caller's
    /// modifier, which Kotlin applies inside the menu's ground and padding.
    pub fn menu(&self, entries: &[MenuEntry], inside: Vec<Modifier>) -> Node {
        let gaps: Vec<bool> = entries.iter().enumerate().map(|(i, e)| i > 0 && e.separator_before).collect();
        self.menu_of(entries.iter().map(|entry| self.menu_row(entry)).collect(), &gaps, inside)
    }

    /// A menu of rows made already, half a line apart where `gaps` says one starts a group.
    pub fn menu_of(&self, lines: Vec<Node>, gaps: &[bool], inside: Vec<Modifier>) -> Node {
        let mut rows = Vec::new();
        for (i, line) in lines.into_iter().enumerate() {
            if gaps.get(i).copied().unwrap_or(false) {
                rows.push(Node::space().with(Modifier::Height(self.px(LINE / 2.0))));
            }
            rows.push(line);
        }
        let pad = self.px(MENU_INSET - WORD_PAD);
        let mut chain = vec![
            Modifier::Ground(Ground::Over(self.colors.paper)),
            Modifier::Padding(pad, self.px(8.0), pad, self.px(8.0)),
        ];
        chain.extend(inside);
        Node::column(0, Bias::START, rows).outside(chain)
    }

    /// A note: its words and an action beside them, on a ground (`Notice`).
    pub fn notice(&self, message: &str, action: Option<&str>) -> Node {
        self.notice_pressed("note", message, action.map(|words| (words, Press::hold())), None)
    }

    /// A note known as `name`, whose action is the press beside its word. Its words are said whole: where they would take more than three lines beside the action,
    /// as with large letters on a phone, the action stands under them. A `second` stands
    /// before it, quieter.
    pub fn notice_pressed(
        &self,
        name: &str,
        message: &str,
        action: Option<(&str, Press)>,
        second: Option<(&str, Press)>,
    ) -> Node {
        const BESIDE: f32 = 3.5;
        const LINES: usize = 10;
        let (gutter, unit2) = (self.px(16.0), self.px(8.0));
        let (kit, message) = (self.clone(), message.to_string());
        let own = |it: Option<(&str, Press)>| it.map(|(words, press)| (words.to_string(), press));
        let (action, second) = (own(action), own(second));
        let laid = move |room: Constraints| {
            let words = kit.nu_text(&message, Role::Text, kit.colors.ink, Some(LINES), TextAlign::Left);
            let Some((action, press)) = &action else { return words };
            let action = kit.action(action, ActionStyle { primary: true, ..ActionStyle::default() });
            let mut action = action.outside(vec![Modifier::Press(press.clone())]);
            if let Some((words, press)) = &second {
                let away = kit.action(words, ActionStyle::default()).pressing(press.clone());
                action = Node::row(gutter, Bias::START, vec![away, action]);
            }
            let whole = Constraints::up_to(room.max_width, INFINITY);
            let taken = measure(&action, whole).bounds.width + gutter;
            let left = Constraints::up_to((room.max_width - taken).max(0), INFINITY);
            let line = tokens().types.text.line_height * kit.sp(Role::Text);
            if measure(&words, left).bounds.height as f32 > line * BESIDE {
                return Node::column(0, Bias::END, vec![words, action]);
            }
            Node::row(gutter, Bias::CENTER, vec![words.weighted(1.0, false), action])
        };
        Node::build((Bias::START, Bias::START), laid).is(Is::a(What::Note).known(name)).outside(vec![
            Modifier::WidthIn(0, self.px(480.0)),
            Modifier::Ground(Ground::Over(self.colors.paper)),
            Modifier::Padding(gutter, unit2, gutter, unit2),
        ])
    }
}

/// The words in `node` that say `value` made a field's own, given the composing span and the caret: the value's text,
/// wherever it is in it. What is being made at the caret, `making`, is drawn there with the caret after it.
fn set_typing(
    node: &mut Node,
    value: &str,
    composing: Option<(usize, usize)>,
    caret: Option<(Caret, Colors)>,
    making: Option<&str>,
) {
    if let crate::layout::Kind::Text(words) = &mut node.kind
        && words.text == value
    {
        let (mut composing, mut caret) = (composing, caret);
        if let (Some((at, _)), Some(made)) = (&mut caret, making) {
            let (from, to) = at.chosen().unwrap_or((at.at, at.at));
            if let (Some(before), Some(after)) = (value.get(..from), value.get(to..)) {
                words.text = [before, made, after].concat();
                *at = Caret::at(from + made.len());
                composing = Some((from, from + made.len()));
            }
        }
        words.composing = composing;
        words.caret = caret.map(|(caret, colours)| (caret.at, colours.caret));
        words.chosen = caret.and_then(|(caret, colours)| Some((caret.chosen()?, colours.selection)));
        words.field = true;
        return;
    }
    for child in &mut node.children {
        set_typing(child, value, composing, caret, making);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_action_says_what_follows_its_words() {
        assert_eq!(action_words("Import", true, false), "Import\u{2026}");
        assert_eq!(action_words("All decks", false, true), "All decks \u{2192}");
        assert_eq!(action_words("Open\u{2026}", true, false), "Open\u{2026}");
    }

    /// A field drawn on a raster `width` × `height` pixels, its pixels.
    fn drawn(node: &Node) -> Vec<u8> {
        let (width, height) = (240, 40);
        let mut placed = crate::layout::measure(node, crate::layout::Constraints::fixed(width, height));
        let mut surface = skia_safe::surfaces::raster_n32_premul((width, height)).expect("a surface");
        placed.paint(surface.canvas());
        let info = surface.image_info();
        let mut pixels = vec![0u8; info.compute_min_byte_size()];
        assert!(surface.read_pixels(&info, &mut pixels, info.min_row_bytes(), (0, 0)));
        pixels
    }

    #[test]
    fn a_composing_span_is_underlined_and_nothing_else_changes() {
        let fonts = crate::fonts::Fonts::new().expect("the fonts");
        let kit = Kit::new(fonts, *crate::tokens::tokens().colors(crate::tokens::Look::Light, false), 1.0);
        let field = |said: &str, span| {
            let end = Caret { at: said.len(), from: said.len() };
            drawn(&kit.field_typed(said, None, "Search", Some(end), span))
        };
        assert_ne!(field("neue", Some((1, 4))), field("neue", None));
        // A span that is not on the text's boundaries is drawn as no span.
        assert_eq!(field("ne\u{fc}", Some((3, 4))), field("ne\u{fc}", None));
    }

    /// A field in a line that moves sideways: the caret stands in the boxes that scroll down, and in no other.
    #[test]
    fn a_caret_is_told_of_every_box_that_scrolls_down_and_of_none_that_moves_sideways() {
        use crate::layout::{Constraints, Modifier, measure};
        let fonts = crate::fonts::Fonts::new().expect("the fonts");
        let kit = Kit::new(fonts, *crate::tokens::tokens().colors(crate::tokens::Look::Light, false), 1.0);
        let space = |width, height| Node::space().with(Modifier::Width(width)).with(Modifier::Height(height));
        let field = Node::row(0, Bias::START, vec![kit.typed("Lantern", Some(Caret::at(7)), None), space(400, 10)])
            .with(Modifier::HorizontalScrolled(0))
            .outside(vec![Modifier::Named("scroll:across".into())]);
        let page = Node::column(0, Bias::START, vec![space(10, 60), field, space(10, 200)])
            .with(Modifier::VerticalScrolled(0, 25))
            .outside(vec![Modifier::Named("scroll:down".into()), Modifier::Height(100)]);
        let boxes = measure(&page, Constraints::up_to(120, 100)).caret_in();
        assert_eq!(boxes.iter().map(|b| (b.name.as_str(), b.room)).collect::<Vec<_>>(), [("scroll:down", 100)]);
        assert!(
            (58..63).contains(&boxes[0].top) && boxes[0].foot > boxes[0].top,
            "from the top of what it holds: {boxes:?}"
        );
    }

    #[test]
    fn what_is_chosen_stands_on_its_own_colour_and_has_no_caret() {
        let fonts = crate::fonts::Fonts::new().expect("the fonts");
        let kit = Kit::new(fonts, *crate::tokens::tokens().colors(crate::tokens::Look::Light, false), 1.0);
        let field = |caret| drawn(&kit.typed("Lantern", Some(caret), None).with(Modifier::FillMaxWidth));
        // The first row, over the letters: only what is behind them and a caret are drawn there.
        let row = |pixels: &[u8]| (0..240).map(|x| pixels[x * 4 + 3]).collect::<Vec<_>>();
        let (closed, open) = (row(&field(Caret::at(7))), row(&field(Caret { at: 7, from: 0 })));
        let end = closed.iter().position(|alpha| *alpha > 0).expect("a caret");
        assert!(closed[end + 3..].iter().all(|alpha| *alpha == 0) && closed.contains(&255), "nothing else in that row");
        assert!(open[1..end - 1].iter().all(|alpha| *alpha == kit.colors.selection.a()), "{open:?}");
        assert!(open.iter().all(|alpha| *alpha != 255), "no caret");
    }

    /// On Android a Label twice as large is twice as wide, a Title only 34 for its 20 and a line of Text 26 for its 14.
    #[test]
    fn android_sets_each_role_by_its_table_and_the_desktop_multiplies() {
        let kit = |scale: f32, curved: bool| {
            let mut kit =
                Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(crate::tokens::Look::Light, false), 2.0);
            kit.curved = curved;
            kit.with_text(scale)
        };
        for (role, scale) in
            [(Role::Label, 2.0), (Role::Text, 26.0 / 14.0), (Role::TextMedium, 26.0 / 14.0), (Role::Title, 1.7)]
        {
            assert_eq!(
                kit(2.0, true).width_of("A made-up name", role),
                kit(scale, false).width_of("A made-up name", role),
                "{role:?}"
            );
        }
        for (kit, sp) in [(kit(1.0, true), 2.0), (kit(1.15, true), 2.18), (kit(1.15, false), 2.3)] {
            assert!((kit.sp(Role::Title) - sp).abs() < 0.001, "{}, not {sp}", kit.sp(Role::Title));
        }
    }
}
