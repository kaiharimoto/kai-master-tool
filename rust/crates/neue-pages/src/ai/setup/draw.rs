//! The setup drawn: one step at a time, in the panel, or over the whole window the first time with the way through beside it.

use neue_core::ai::cli::account::Pays;
use neue_core::ai::providers::providers::{self, COMPATIBLE, ConnectKind, Os, Provider, Wire};
use neue_core::ai::providers::setup_guide;
use neue_core::ai::providers::setup_steps::SetupStep;
use neue_core::ai::providers::{model_names, saved_connections};
use neue_core::ai::wire::anthropic_models;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::kotlin;
use neue_kit::grounds::Ground;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, INFINITY, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use super::helper;
use super::way::Way;
use super::{
    ADD, ANEW, BACK, CHECK, CLOSE, COPY, EFFORT, FROM_ENV, GUIDE, KEY_PAGE, KIND, Line, MESSAGE, MINE, MODEL, MODELS,
    NEXT, NOT_NOW, PICKS, PRESET, PROVIDER, READS, SCROLL, SHOW, SHOW_ME, START, STEP, TERMINAL, TRY_TOOLS, USE,
    Wizard, commands, effort_said, in_environment, on_device, os, way,
};
use crate::ai::state::{AiState, Writing};
use crate::shell::{App, keys};

/// What lies under the first setup, so that nothing of the page is reached through it.
const VEIL: &str = "ai:setup:veil";
/// From this many dp across, the way through stands beside the step.
const WIDE: f32 = 840.0;

const PLAIN: ActionStyle = ActionStyle { primary: false, disabled: false, opens: false, goes: false, toggled: None };
const GOES: ActionStyle = ActionStyle { goes: true, ..PLAIN };
const ON: ActionStyle = ActionStyle { primary: true, goes: true, ..PLAIN };

struct Sheet<'a> {
    kit: &'a Kit,
    app: &'a App,
    ai: &'a AiState,
    w: &'a Wizard,
}

/// The setup in the panel (`SetupWizard`), scrolled as one.
pub(in crate::ai) fn panel(kit: &Kit, app: &App, ai: &AiState) -> Node {
    let sheet = Sheet { kit, app, ai, w: &ai.wizard };
    let lines = if ai.wizard.saved && app.settings().ai.connection().is_some() { sheet.saved() } else { sheet.step() };
    let around = kit.px(16.0);
    sheet.column(16.0, lines).outside(vec![
        Modifier::FillMaxSize,
        Modifier::Named(SCROLL.into()),
        Modifier::VerticalScrolled(0, app.scrolled(SCROLL)),
        Modifier::Padding(around, around, around, around),
    ])
}

/// Ai's first setup over the whole window (`AiSetupScreen`).
pub(crate) fn whole(kit: &Kit, app: &App, (width, height): (i32, i32)) -> Node {
    if crate::GUESTS_ALONE {
        return Node::space();
    }
    let empty = AiState::default();
    let ai = app.held::<AiState>().unwrap_or(&empty);
    let (w, called) = (&ai.wizard, app.assistant());
    let sheet = Sheet { kit, app, ai, w };
    let wide = width as f32 / kit.density >= WIDE;
    let bar = Node::row(
        kit.px(12.0),
        Bias::CENTER,
        vec![
            kit.label(&format!("Setting up {called}"), false),
            Node::space().weighted(1.0, true),
            sheet.action(if sheet.w.at() == SetupStep::Done { "Done" } else { "Not now" }, NOT_NOW, PLAIN),
        ],
    )
    .outside(vec![
        Modifier::FillMaxWidth,
        Modifier::Height(kit.px(48.0)),
        Modifier::Padding(kit.px(24.0), 0, kit.px(12.0), 0),
    ]);
    let mut parts = Vec::new();
    if wide {
        let around = kit.px(24.0);
        parts.push(sheet.column(32.0, std::iter::once(sheet.rail()).chain(sheet.needs()).collect()).outside(vec![
            Modifier::Width(kit.px(320.0)),
            Modifier::FillMaxHeight,
            Modifier::Named("scroll:setup-rail".into()),
            Modifier::VerticalScrolled(0, app.scrolled("scroll:setup-rail")),
            Modifier::Padding(around, around, around, around),
        ]));
    }
    let around = if wide { (kit.px(48.0), kit.px(48.0)) } else { (kit.px(16.0), kit.px(24.0)) };
    let body = sheet.column(20.0, sheet.large(wide)).outside(vec![
        Modifier::WidthIn(0, kit.px(600.0)),
        Modifier::FillMaxWidth,
        Modifier::Padding(around.0, around.1, around.0, around.1),
    ]);
    let body = Node::stack((Bias::CENTER, Bias::START), vec![body]).outside(vec![
        Modifier::FillMaxHeight,
        Modifier::Named(SCROLL.into()),
        Modifier::VerticalScrolled(0, app.scrolled(SCROLL)),
        Modifier::FillMaxWidth,
    ]);
    parts.push(body.weighted(1.0, true));
    let below = Node::row(0, Bias::START, parts).with(Modifier::FillMaxWidth).weighted(1.0, true);
    let size = [Modifier::Width(width), Modifier::Height(height)];
    let is = Modifier::Is(Box::new(Is::a(What::Dialog).called(format!("Setting up {called}"))));
    let paper = [Modifier::Press(Press::hold()), Modifier::Ground(Ground::Paper(kit.colors.paper))];
    let page = Node::column(0, Bias::START, vec![bar, below]);
    let page = page.outside(std::iter::once(is).chain(size.clone()).chain(paper).collect());
    let veil = Node::space().outside(size.into_iter().chain([Modifier::Press(Press::new(VEIL))]).collect());
    Node::stack((Bias::START, Bias::START), vec![veil, page])
}

/// Who may connect it: each provider has its own rule, and it is said before one is chosen.
const AGE: &str = "For people who are 18 or older, or as your provider allows.";

impl Sheet<'_> {
    fn column(&self, gap: f32, lines: Vec<Node>) -> Node {
        Node::column(self.kit.px(gap), Bias::START, lines).with(Modifier::FillMaxWidth)
    }

    fn words(&self, words: &str) -> Node {
        self.kit.words(words, false, false)
    }

    fn quiet(&self, words: &str) -> Node {
        self.kit.words(words, false, true)
    }

    fn medium(&self, words: &str) -> Node {
        self.kit.words(words, true, false)
    }

    fn action(&self, words: &str, name: &str, style: ActionStyle) -> Node {
        self.kit.action(words, style).pressing(Press::new(name))
    }

    /// The same, unless something is still wanted.
    fn unless(&self, words: &str, name: &str, style: ActionStyle, off: Option<&str>) -> Node {
        let style = ActionStyle { disabled: off.is_some(), ..style };
        self.kit.action(words, style).pressing(Press::new(name).unless(off.is_some(), off))
    }

    /// Actions on a line, the first of them flush with the words over it.
    fn actions(&self, mut all: Vec<Node>) -> Node {
        let first = all.remove(0).outside(vec![self.kit.flush_start()]);
        all.insert(0, first);
        self.kit.across(0, all)
    }

    fn flush(&self, node: Node) -> Node {
        node.outside(vec![self.kit.flush_start()])
    }

    /// A mark and a line beside it, `between` dp apart.
    fn marked(&self, mark: &str, line: &str, between: f32) -> Node {
        Node::row(self.kit.px(between), Bias::START, vec![self.quiet(mark), self.words(line).weighted(1.0, false)])
    }

    fn field(&self, line: Line, label: Option<&str>, placeholder: &str) -> Node {
        let field = self.w.field(line);
        let caret = (self.ai.writing == Some(Writing::Setup(line))).then(|| field.caret());
        let drawn = self.kit.field_typed(field.text(), label, placeholder, caret, None);
        let name = line.name();
        // One with no words over it is not called by its example.
        let called = match line {
            Line::Address => Some("Its address".to_string()),
            _ => None,
        };
        let press = Press { called: called.filter(|_| label.is_none()), ..Press::field(&name) };
        drawn.outside(vec![Modifier::FillMaxWidth, Modifier::Press(press)]).named(name)
    }

    /// `SecretField`: the key as dots, unless it is asked to be shown while it is typed. What reads the window has the dots.
    fn key_field(&self, placeholder: &str) -> Node {
        let (kit, field, name) = (self.kit, &self.w.key, Line::Key.name());
        let caret = (self.ai.writing == Some(Writing::Setup(Line::Key))).then(|| field.caret());
        let own = kit.secret_typed(field.text(), self.w.shown, placeholder, caret);
        let own = own.outside(vec![Modifier::Press(Press::field(&name))]).named(name).weighted(1.0, true);
        let shows = self.action(if self.w.shown { "Hide" } else { "Show" }, SHOW, PLAIN);
        Node::row(kit.px(8.0), Bias::CENTER, vec![own, shows]).with(Modifier::FillMaxWidth)
    }

    /// `Option`: a big choice, and what it does under it.
    fn option(&self, name: String, (title, line): (&str, &str), selected: bool, off: Option<&str>) -> Node {
        let kit = self.kit;
        let press = Press { label: Some(title.to_string()), ..Press::new(name) }.unless(off.is_some(), off);
        let said = vec![kit.words(title, selected, !selected || off.is_some()), self.quiet(line)];
        Node::column(0, Bias::START, said).outside(vec![
            Modifier::Is(Box::new(Is::a(What::Choice).on(selected))),
            Modifier::FillMaxWidth,
            Modifier::Press(press),
        ])
    }

    /// The step's place among the others, and the way back from it.
    fn place(&self, whole: bool) -> Node {
        let w = self.w;
        let steps = w.steps();
        let at = steps.iter().position(|step| *step == w.at()).unwrap_or_default() + 1;
        // How many there are is known once the way is.
        let words = if w.changes.is_some() {
            // No way of so many steps: one thing of a connection that is there is changed.
            w.label.text().to_string()
        } else if w.provider.is_some() {
            format!("Step {at} of {}", steps.len())
        } else {
            format!("Step {at}")
        };
        let step = self.kit.label(&words, true);
        // Over the whole window it is as wide as the row lets it be, and in the panel as its words are.
        let mut row =
            if whole { vec![step.weighted(1.0, true)] } else { vec![step, Node::space().weighted(1.0, true)] };
        if w.back().is_some() || self.app.settings().ai.connection().is_some() {
            row.push(self.action("Back", BACK, PLAIN));
        }
        Node::row(if whole { 0 } else { self.kit.px(8.0) }, Bias::CENTER, row).with(Modifier::FillMaxWidth)
    }

    fn title(&self, words: &str) -> Node {
        let kit = self.kit;
        kit.nu_text(words, Role::Title, kit.colors.ink, Some(2), TextAlign::Left).is(Is::a(What::Heading))
    }

    /// Whether this is the first of the provider's own steps, where what it needs is said.
    fn begins(&self) -> bool {
        self.w.provider.is_some() && matches!(self.w.at(), SetupStep::Install | SetupStep::Key | SetupStep::Server)
    }

    /// What to send to whoever looks after the computer the model runs on, where that is not this device.
    fn asks(&self) -> Option<&'static str> {
        let server = self.w.at() == SetupStep::Server && on_device(self.app);
        self.w.provider.filter(|_| server).and_then(helper::message)
    }

    /// The step's own title.
    fn heading(&self) -> String {
        match (self.w.at(), self.w.provider) {
            (SetupStep::Connect | SetupStep::Name | SetupStep::Permissions, _) => "Which of these is you?".to_string(),
            (SetupStep::Provider, _) if self.w.way == Some(Way::Plan) => "Which of the two?".to_string(),
            (SetupStep::Provider, _) if self.w.way == Some(Way::Own) => "What runs it?".to_string(),
            (SetupStep::Provider, _) => "Whose model?".to_string(),
            (SetupStep::Key, Some(p)) if Way::of(p) == Way::Google => "Get a free key from Google".to_string(),
            (SetupStep::Key, Some(p)) if p.id != COMPATIBLE.id => format!("Get a key from {}", way::company(p)),
            (SetupStep::Server, _) if self.w.changes.is_some() => "Its new address".to_string(),
            (SetupStep::Server, _) if self.asks().is_some() => "Ask for its address".to_string(),
            (SetupStep::Done, _) => format!("{} is ready", self.app.assistant()),
            (step, _) => step.title().to_string(),
        }
    }

    fn step(&self) -> Vec<Node> {
        let mut lines = vec![self.place(false), self.title(&self.heading())];
        lines.extend(self.needs().filter(|_| self.begins()));
        lines.push(self.own());
        lines.extend(self.trouble());
        lines
    }

    fn large(&self, wide: bool) -> Vec<Node> {
        let mut lines = vec![self.place(true)];
        lines.extend((self.w.at() == SetupStep::Connect).then(|| self.welcome()));
        lines.push(self.title(&self.heading()));
        lines.extend(self.needs().filter(|_| !wide && self.begins()));
        lines.push(self.own());
        lines.extend(self.trouble());
        lines
    }

    /// What Ai is, said once, before anything is asked.
    fn welcome(&self) -> Node {
        self.column(
            12.0,
            vec![
                self.title(&format!("Meet {}.", self.app.assistant())),
                self.words(
                    "An assistant you can talk to. It builds a deck with you, changes the one that is open, explains a \
                     card, plans your siding and writes a guide to your deck.",
                ),
                self.words("It can be free: a Google account is enough. Setting it up takes about two minutes."),
                Node::space().with(Modifier::Height(self.kit.px(tokens().grid.line as f32))),
            ],
        )
    }

    /// The way through: each step of the path so far, the ones done a way back to them.
    fn rail(&self) -> Node {
        let (kit, w) = (self.kit, self.w);
        let steps = w.steps();
        let here = steps.iter().position(|step| *step == w.at()).unwrap_or_default();
        let unit = kit.px(tokens().grid.unit as f32);
        let line = kit.px(tokens().grid.line as f32);
        let mut rows = vec![kit.section("The steps").outside(vec![Modifier::Padding(0, 0, 0, kit.px(8.0))])];
        rows.extend(steps.iter().enumerate().map(|(i, step)| {
            let (done, current) = (i < here, i == here);
            let said = |words: &str| kit.words(words, current, !current && !done);
            let mut row = vec![said(&format!("{:02}", i + 1)), said(short(*step)).weighted(1.0, true)];
            row.extend(done.then(|| kit.label("Done", true)));
            let mut outside = vec![Modifier::FillMaxWidth, Modifier::HeightIn(line, INFINITY)];
            if done {
                outside.push(Modifier::Press(Press::new(format!("{STEP}{i}")).caption("Back to")));
            }
            outside.push(Modifier::Padding(0, unit, 0, unit));
            Node::row(kit.px(12.0), Bias::CENTER, row).outside(outside)
        }));
        if w.provider.is_none() {
            // Until a provider is chosen, its own steps are not known yet.
            let row = vec![self.quiet("\u{b7}\u{b7}"), self.quiet("Connecting it, and ready")];
            rows.push(Node::row(kit.px(12.0), Bias::START, row).with(Modifier::Padding(0, unit, 0, unit)));
        }
        self.column(2.0, rows)
    }

    /// What to have ready for the way chosen (`SetupGuide.needs`).
    fn needs(&self) -> Option<Node> {
        let way = self
            .w
            .way
            .filter(|_| self.w.at() != SetupStep::Done && self.asks().is_none() && self.w.changes.is_none())?;
        let lines = setup_guide::needs(Some(way.kind()), self.w.provider, on_device(self.app));
        let marked = lines.iter().map(|line| self.marked("\u{2013}", line, 8.0));
        Some(self.column(6.0, std::iter::once(self.kit.section("You will need")).chain(marked).collect()))
    }

    /// The ways this step goes wrong, and what to do (`SetupGuide.trouble`).
    fn trouble(&self) -> Option<Node> {
        let all = setup_guide::trouble(self.w.at(), self.w.provider, on_device(self.app));
        // What a key's check came back with is said under the key, in words of its own.
        if all.is_empty() || self.w.at() == SetupStep::Key {
            return None;
        }
        if self.asks().is_some() {
            // It was found.
            if self.w.good.is_some() {
                return None;
            }
            let fix = "Is the computer on, with the server running? Are both of you on the same Wi-Fi? A guest network often \
                       keeps devices apart.";
            let lines = vec![self.kit.section("If it is not found"), self.quiet(fix)];
            let over = self.kit.px(tokens().grid.line as f32);
            return Some(self.column(8.0, lines).outside(vec![Modifier::Padding(0, over, 0, 0)]));
        }
        let one = |t: &setup_guide::Trouble| self.column(2.0, vec![self.words(&t.problem), self.quiet(&t.fix)]);
        let lines = std::iter::once(self.kit.section("If something goes wrong")).chain(all.iter().map(one)).collect();
        let over = self.kit.px(tokens().grid.line as f32);
        Some(self.column(8.0, lines).outside(vec![Modifier::Padding(0, over, 0, 0)]))
    }

    /// The step itself, and what its last check found.
    fn own(&self) -> Node {
        let mut lines = match self.w.at() {
            SetupStep::Connect | SetupStep::Name | SetupStep::Permissions => self.connecting(),
            SetupStep::Provider => self.providers(),
            SetupStep::Install => self.installing(),
            SetupStep::SignIn => self.signing_in(),
            SetupStep::Key => self.keyed(),
            SetupStep::Server => self.serving(),
            SetupStep::Model => self.modelled(),
            SetupStep::Done => self.done(),
        };
        lines.extend(self.w.message.as_deref().map(|words| self.medium(words)));
        lines.extend(self.w.aside.as_deref().map(|words| self.quiet(words)));
        if self.w.lost {
            lines.push(self.flush(self.action("Delete the old keys and start anew", ANEW, PLAIN)));
        }
        lines.extend(self.w.good.as_deref().map(|words| self.words(words)));
        self.column(16.0, lines)
    }

    /// The connections already made, shown first when Setup is pressed with one in place (`SavedStep`).
    fn saved(&self) -> Vec<Node> {
        let prefs = &self.app.settings().ai;
        let active = prefs.connection().map(|c| c.id.as_str());
        let name = &prefs.name;
        let mut lines = vec![
            self.title("Your connections"),
            self.quiet(&format!(
                "{name} talks through the one chosen. Choose another, or add a new one: keys you gave before are kept and \
                 offered again."
            )),
        ];
        lines.extend(prefs.connections.iter().enumerate().map(|(i, c)| {
            let provider = providers::by_id(Some(&c.provider)).map(|p| p.label);
            let title = if kotlin::is_blank(&c.label) { provider.unwrap_or(&c.provider) } else { &c.label };
            let model = if kotlin::is_blank(&c.model) { "Default model" } else { &c.model };
            let address = c.base_url.as_deref().map(|base| saved_connections::address(Some(base)));
            let on = active == Some(&*c.id);
            let line: Vec<&str> = [
                Some(model),
                provider.filter(|label| *label != c.label),
                address.as_deref().map(|at| at.strip_prefix("https://").unwrap_or(at)),
                on.then_some("in use"),
            ]
            .into_iter()
            .flatten()
            .collect();
            self.option(format!("{USE}{i}"), (title, &line.join(" \u{b7} ")), on, None)
        }));
        lines.push(self.actions(vec![self.action("Close", CLOSE, PLAIN), self.action("Add a connection", ADD, ON)]));
        lines
    }

    fn connecting(&self) -> Vec<Node> {
        let desk = self.ai.ways.as_ref().map_or(!self.app.android, |ways| ways.runs_apps());
        let mut lines = vec![self.quiet(&format!(
            "{} thinks with a service outside Neue. Neue charges nothing for it; the service may.",
            self.app.assistant()
        ))];
        lines.extend(Way::ALL.iter().enumerate().map(|(i, way)| {
            let there = *way != Way::Plan || desk;
            let line = if there { way.line() } else { "Nothing more to pay, but only on a computer: set it up there." };
            self.who(format!("{KIND}{i}"), (way.title(), line), (!there).then_some("Desktop only"))
        }));
        lines.push(self.quiet(AGE));
        lines
    }

    /// A way to choose, in ink as anything to press is, and what it costs under it in quiet.
    fn who(&self, name: String, (title, line): (&str, &str), off: Option<&str>) -> Node {
        let kit = self.kit;
        let press = Press { label: Some(title.to_string()), ..Press::new(name) }.unless(off.is_some(), off);
        let said = format!("{title} \u{2192}");
        let said = vec![kit.words(&said, false, off.is_some()), self.quiet(line)];
        Node::column(0, Bias::START, said).outside(vec![Modifier::FillMaxWidth, Modifier::Press(press)])
    }

    fn providers(&self) -> Vec<Node> {
        let Some(way) = self.w.way else { return Vec::new() };
        let os = os(self.ai, self.app);
        let one = |(i, p): (usize, &&'static Provider)| {
            let off = (!providers::available(p, os)).then_some("Desktop only");
            self.who(format!("{PROVIDER}{i}"), (p.label, p.blurb), off)
        };
        way.providers().iter().enumerate().map(one).collect()
    }

    /// A command to copy, in code's own face, with Copy beside it.
    fn command(&self, i: usize, command: &str) -> Node {
        let unit = self.kit.px(tokens().grid.unit as f32);
        let copy = if self.w.copied == Some(i) { "Copied" } else { "Copy" };
        let row = vec![self.kit.code(command).weighted(1.0, true), self.action(copy, &format!("{COPY}{i}"), PLAIN)];
        Node::row(self.kit.px(8.0), Bias::CENTER, row)
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, unit, 0, unit)])
    }

    fn commands(&self) -> Vec<Node> {
        commands(self.ai, self.app).iter().enumerate().map(|(i, command)| self.command(i, command)).collect()
    }

    fn again(&self) -> Node {
        let checking = self.w.checking();
        let words = if checking { "Checking" } else { "Check again" };
        self.unless(words, CHECK, ActionStyle { primary: true, ..PLAIN }, checking.then_some("Checking"))
    }

    fn installing(&self) -> Vec<Node> {
        let Some((p, program)) = self.w.provider.and_then(|p| Some((p, p.program?))) else { return Vec::new() };
        if self.w.program.is_some() {
            return vec![self.flush(self.action("Next", NEXT, ON))];
        }
        let mut lines =
            vec![self.quiet(&format!("Install {} with one of these, in a terminal. It takes a minute.", p.label))];
        lines.extend(self.commands());
        lines.push(self.actions(vec![self.action("Open a terminal", TERMINAL, PLAIN), self.again()]));
        let place = if os(self.ai, self.app) == Os::Windows {
            format!("C:\\\u{2026}\\{program}.exe")
        } else {
            format!("/\u{2026}/{program}")
        };
        lines.push(self.field(Line::Program, Some("Installed somewhere unusual? Its full path"), &place));
        if p.docs.is_some() {
            lines.push(self.flush(self.action(&format!("{}'s own guide", p.label), GUIDE, GOES)));
        }
        lines
    }

    fn signing_in(&self) -> Vec<Node> {
        let Some(p) = self.w.provider.filter(|_| self.w.program.is_some()) else { return Vec::new() };
        let mut lines = Vec::new();
        if let Some(caution) = p.caution {
            let over = self.kit.px(4.0);
            lines.push(self.words(caution).outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, over, 0, over)]));
        }
        if let Some(account) = self.w.account.as_ref().filter(|a| a.signed_in == Some(true)) {
            // By a key the plan is still one press away; by a plan the person may see that it is somebody else's.
            let (style, other) = match account.pays {
                Pays::Key => (PLAIN, self.action("Sign in", TERMINAL, ON)),
                _ => (ON, self.action("Another account", TERMINAL, ActionStyle { opens: true, ..PLAIN })),
            };
            let next = self.action("Next", NEXT, style);
            lines.push(self.actions(if account.pays == Pays::Key { vec![other, next] } else { vec![next, other] }));
            return lines;
        }
        lines.push(self.quiet(if p.wire == Wire::ClaudeCli {
            "Sign Claude Code in to your Claude account: a terminal opens, your browser asks you to log in, then come back \
             here."
        } else {
            "Sign Codex in with your ChatGPT account: a terminal opens, your browser asks you to log in, then come back here."
        }));
        lines.extend(self.commands());
        lines.push(self.actions(vec![self.action("Sign in", TERMINAL, ON), self.again()]));
        lines
    }

    /// Numbered steps, `01` to `04`, one a line.
    fn numbered(&self, lines: &[&str]) -> Node {
        let one = |(i, line): (usize, &&str)| self.marked(&format!("{:02}", i + 1), line, 10.0);
        self.column(6.0, lines.iter().enumerate().map(one).collect())
    }

    fn keyed(&self) -> Vec<Node> {
        let (w, Some(p)) = (self.w, self.w.provider) else { return Vec::new() };
        let compatible = p.id == COMPATIBLE.id;
        let who = way::company(p);
        let mut lines = Vec::new();
        if !compatible {
            lines.push(self.quiet(&format!(
                "A key is a long password that {who} makes for you. It lets {} think with {who}'s model.",
                self.app.assistant()
            )));
        }
        lines.push(self.numbered(steps_to_a_key(p)));
        if compatible {
            lines.extend(self.compatible());
        }
        if w.key_page.is_some() {
            // The page first; once there is a key, trying it.
            let style = if w.key().is_empty() { ON } else { GOES };
            let words = if compatible { "Open the key page".to_string() } else { format!("Open {who}'s page") };
            lines.push(self.flush(self.action(&words, KEY_PAGE, style)));
        }
        if let Some(page) = w.key_page.as_ref().filter(|_| w.opened) {
            let page = page.trim_start_matches("https://");
            lines.push(self.quiet(&format!("It opens in your browser. On another device, go to {page}.")));
        }
        let none = w.key().is_empty();
        if let Some((name, _)) = in_environment(self.ai).filter(|_| none) {
            lines.push(self.flush(self.action(&format!("Use the key in {name}"), FROM_ENV, PLAIN)));
        }
        lines.push(self.key_field("Paste it here"));
        if w.gone && w.held.is_none() {
            lines.push(self.words("Your key was not kept when this was closed. Paste it again."));
        }
        if let Some(held) = &w.held {
            lines.push(self.words(&match &held.from {
                Some(from) => {
                    format!("The key saved with \u{201c}{from}\u{201d} is used. Paste another to change it.")
                }
                None => "Your key is in hand, and is not shown again. Paste another to change it.".to_string(),
            }));
        }
        let place = if on_device(self.app) { "device" } else { "computer" };
        lines.push(self.quiet(&format!(
            "Once {} is ready the key is kept on this {place}, in a store of its own: never in a deck file, an export or a \
             conversation.",
            self.app.assistant()
        )));
        let problem = providers::key_problem(p, w.key()).filter(|_| !none);
        lines.extend(problem.map(|words| self.medium(&words)));
        let off = if compatible && providers::address_problem(w.address.text()).is_some() {
            Some("The address first")
        } else if none {
            Some("Paste the key first")
        } else {
            w.checking().then_some("Checking")
        };
        let words = if w.checking() { "Checking" } else { "Check the key" };
        lines.push(self.flush(self.unless(words, CHECK, if none { GOES } else { ON }, off)));
        lines
    }

    fn tags(&self, tags: Vec<Node>) -> Node {
        let gap = self.kit.px(6.0);
        Node::flow(gap, Along::Start, gap, tags)
    }

    /// Another provider's own fields: a known one's filled in with a tap, or its address typed from its docs.
    fn compatible(&self) -> Vec<Node> {
        let (kit, w) = (self.kit, self.w);
        let now = saved_connections::address(Some(w.address.text()));
        let tag = |name: String, words: &str, on: bool| {
            kit.tag(words, on, None).pressing(Press::new(name).caption("Fill in"))
        };
        let mine = saved_connections::presets(&self.app.settings().ai.connections);
        let mut lines = Vec::new();
        if !mine.is_empty() {
            let one = |(i, c): (usize, &neue_core::stored::generated::AiConnection)| {
                let address = saved_connections::address(c.base_url.as_deref());
                let words = if kotlin::is_blank(&c.label) { &address } else { &c.label };
                tag(format!("{MINE}{i}"), words, now == address && w.label.text() == c.label)
            };
            lines.push(kit.label("Yours, saved before", false));
            lines.push(self.tags(mine.iter().enumerate().map(one).collect()));
            lines.push(kit.label("Or a known provider", false));
        }
        let known = providers::COMPATIBLE_PRESETS.iter().enumerate();
        lines.push(
            self.tags(
                known.map(|(i, p)| tag(format!("{PRESET}{i}"), p.name, w.address.text() == p.base_url)).collect(),
            ),
        );
        let label = "Name, yours for this connection";
        lines.push(self.field(Line::Label, Some(label), "DeepSeek, Groq, work gateway\u{2026}"));
        lines.push(self.field(Line::Address, Some("API address, up to /v1"), "https://api.example.com/v1"));
        let typed = w.address.text();
        let problem = Some(typed).filter(|base| !kotlin::is_blank(base)).and_then(providers::address_problem);
        lines.extend(problem.map(|words| self.medium(words)));
        lines
    }

    fn serving(&self) -> Vec<Node> {
        let (w, Some(p)) = (self.w, self.w.provider) else { return Vec::new() };
        let away = on_device(self.app);
        let asks = self.asks();
        let read = if away { helper::address(w.address.text(), p) } else { w.address.text().to_string() };
        let typed = read.as_str();
        let place = if asks.is_some() {
            "Paste their answer here, like 192.168.1.20".to_string()
        } else if away {
            providers::example_phone_address(p)
        } else {
            p.base_url.filter(|base| !kotlin::is_blank(base)).unwrap_or("http://localhost:8000/v1").to_string()
        };
        let mut lines = Vec::new();
        let message = |lines: &mut Vec<Node>, message: &str| {
            let read = if w.reads { "Hide the message" } else { "Read the message" };
            lines.push(
                self.actions(vec![self.action("Copy the message", MESSAGE, PLAIN), self.action(read, READS, PLAIN)]),
            );
            lines.extend(w.reads.then(|| self.quiet(message)));
        };
        // Whoever asks for it anew knows the computer, and looks for a number: its line comes first, and how it is found after.
        let anew = w.changes.is_some();
        match asks {
            _ if anew => {}
            Some(asks) => {
                lines.push(self.words(&format!(
                    "{} runs on a computer, not on this device. Send whoever looks after that computer this message: it says \
                     what to do there, and asks for the address. If that is you, read it on the computer.",
                    p.label
                )));
                message(&mut lines, asks);
            }
            None => lines.push(self.quiet(server_words(p, away))),
        }
        lines.push(self.field(Line::Address, None, &place));
        let blank = kotlin::is_blank(typed);
        if away && !blank && providers::is_this_device(typed) {
            let what = if self.app.builder.form.phone() { "phone" } else { "tablet" };
            lines.push(self.medium(&format!(
                "localhost here is this {what}, not your computer. Use the computer's address, like {}.",
                providers::example_phone_address(p)
            )));
        }
        if p.id == providers::CUSTOM.id {
            lines.push(self.key_field("Key, if the server wants one"));
        }
        let allowed = providers::plain_http_allowed(typed);
        // Of an answer with the address in it this is said once it is asked for, and not from its first letter.
        if !blank && !allowed && asks.is_none() {
            lines.push(
                self.medium("Plain http only on this machine or your own network; anything further needs https."),
            );
        }
        let off = if blank || (!allowed && asks.is_none()) {
            Some("An address first")
        } else {
            w.checking().then_some("Looking")
        };
        lines.push(self.flush(self.unless(
            if w.checking() { "Looking, up to ten seconds" } else { "Find it" },
            CHECK,
            ON,
            off,
        )));
        if anew {
            lines.push(self.quiet(if asks.is_some() {
                "Read it on that computer, or send its owner the message."
            } else {
                "Read it on that computer, in its network settings."
            }));
            if let Some(asks) = asks {
                message(&mut lines, asks);
            }
        }
        lines
    }

    fn modelled(&self) -> Vec<Node> {
        let (kit, w, Some(p)) = (self.kit, self.w, self.w.provider) else { return Vec::new() };
        let offered = w.offered();
        let recommended = if p.wire == Wire::Anthropic {
            Some(anthropic_models::DEFAULT.to_string())
        } else {
            way::chosen(p, &offered)
        };
        let mut lines = vec![self.quiet(&match p.wire {
            Wire::ClaudeCli => format!(
                "{} An alias (fable, opus, sonnet\u{2026}) follows the newest of its kind; a full id pins one. {}",
                model_names::default_means(p.id),
                model_names::note(p.id).unwrap_or_default()
            ),
            Wire::CodexCli => "Leave it on the default, or type a model your plan includes.".to_string(),
            _ => match Way::of(p) {
                Way::Own => "The larger the model, the better its answers, and the longer your computer takes over them.",
                Way::Google => "The stronger the model, the better its answers, and the sooner the day's free limit is reached.",
                _ => "The stronger the model, the better its answers, and the more each one costs.",
            }
            .to_string(),
        })];
        let (line, unit) = (kit.px(tokens().grid.line as f32), kit.px(tokens().grid.unit as f32));
        let rows = offered.iter().enumerate().map(|(i, model)| {
            let chosen = w.model.text() == model;
            let words = kit.nu_text(
                &model_names::label(model, p.id),
                if chosen { Role::TextMedium } else { Role::Text },
                kit.colors.ink,
                Some(1),
                TextAlign::Left,
            );
            let mut row = vec![words.weighted(1.0, true)];
            if recommended.as_ref() == Some(model) && !kotlin::is_blank(model) {
                row.push(kit.label("Recommended", true));
            }
            Node::row(kit.px(8.0), Bias::CENTER, row).outside(vec![
                Modifier::Is(Box::new(Is::a(What::Choice).on(chosen))),
                Modifier::FillMaxWidth,
                Modifier::HeightIn(line, INFINITY),
                Modifier::Press(Press::new(format!("{MODEL}{i}")).caption("Choose")),
                Modifier::Padding(0, unit, 0, unit),
            ])
        });
        lines.push(Node::column(0, Bias::START, rows.collect()).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::HeightIn(0, kit.px(280.0)),
            Modifier::Named(MODELS.into()),
            Modifier::VerticalScrolled(0, self.app.scrolled(MODELS)),
        ]));
        let caret = (self.ai.writing == Some(Writing::Setup(Line::Model))).then(|| w.model.caret());
        let name = Line::Model.name();
        let typed = kit.dense_typed(w.model.text(), "Or type a model's id", caret);
        lines.push(typed.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(&name))]).named(name));
        if !p.efforts.is_empty() {
            lines.push(
                self.quiet("How hard it thinks before answering. Higher is slower and costs more; medium suits most."),
            );
            let says = Modifier::Describes("effort".into());
            let menu = kit.choice_menu(&effort_said(&w.effort));
            lines.push(menu.outside(vec![says, Modifier::Press(Press::new(EFFORT))]));
        }
        let some = !kotlin::is_blank(w.model.text());
        if p.kind == ConnectKind::Local || p.id == COMPATIBLE.id {
            let name = self.app.assistant();
            let words = format!("{name} needs a model that can call tools to act in the app. Try it:");
            lines.push(self.quiet(&words));
            let off = if some { w.checking().then_some("Trying") } else { Some("Choose a model") };
            let words = if w.checking() { "Trying" } else { "Try tool use" };
            lines.push(self.flush(self.unless(words, TRY_TOOLS, PLAIN, off)));
        }
        let off = (!some && !p.preset_models.contains(&"")).then_some("Choose a model");
        lines.push(self.flush(self.unless("Next", NEXT, ON, off)));
        lines
    }

    fn done(&self) -> Vec<Node> {
        let (w, Some(p)) = (self.w, self.w.provider) else { return Vec::new() };
        let (who, model) = (w.who(p), w.model.text());
        let through = way::within(&who);
        let thinks = if kotlin::is_blank(model) {
            format!("It thinks with {through}'s own choice of model.")
        } else {
            format!("It thinks with {through}'s {}.", model_names::label(model, p.id))
        };
        let key = keys(DeskAction::AiPanel).filter(|_| !self.app.builder.form.phone() && !on_device(self.app));
        let key = key.map(|key| format!(" or press {key}")).unwrap_or_default();
        let press = format!("Open it any time with its face at the top{key}.");
        let said = |label: &str, words: &str| self.column(2.0, vec![self.kit.label(label, false), self.words(words)]);
        let address = Some(w.address.text()).filter(|base| !kotlin::is_blank(base));
        vec![
            self.words(&if w.key().is_empty() {
                thinks
            } else if providers::typed_address(p) {
                // Many a list of models is open to anybody, so that there is one says nothing of the key.
                format!("{thinks} Your key is kept. Whether it is accepted shows at the first question.")
            } else {
                format!("{thinks} Your key is kept, and is not asked for again.")
            }),
            said("What it costs", &way::costs(p, through, address, model, w.account.as_ref().map(|a| a.pays))),
            said(
                "What it may do",
                "Change a deck when you ask: every change has an Undo. It asks you before it deletes anything.",
            ),
            self.quiet(&press),
            self.quiet(
                "What it may do is in Settings \u{203a} Assistant \u{203a} Permissions, with its model and its name beside \
                 it.",
            ),
            self.flush(self.action("Start chatting", START, ON)),
            self.actions(vec![
                self.action("What can you do?", SHOW_ME, PLAIN),
                self.unless("Another model...", PICKS, PLAIN, None),
            ]),
        ]
    }
}

/// A step's name in the way through.
fn short(step: SetupStep) -> &'static str {
    match step {
        SetupStep::Connect => "Who you are",
        SetupStep::Provider => "With whom",
        step => step.short(),
    }
}

fn steps_to_a_key(p: &Provider) -> &'static [&'static str] {
    match p.id {
        "anthropic" => &[
            "Open the Claude Console and sign in.",
            "Add credit under Billing, if you have not.",
            "Create a key and copy it.",
            "Paste it here and try it.",
        ],
        "openai" => &[
            "Open the OpenAI platform and sign in.",
            "Add credit under Billing, if you have not.",
            "Create a secret key and copy it.",
            "Paste it here and try it.",
        ],
        "gemini" => &[
            "Open Google's page and sign in.",
            "Press Create API key there, and copy what it shows.",
            "Paste it here.",
        ],
        "openrouter" => {
            &["Open OpenRouter and sign in.", "Add credit.", "Create a key and copy it.", "Paste it here and try it."]
        }
        "compatible" => &[
            "Pick the provider below, or type its API address from its docs.",
            "Make a key on its site, add credit if it needs some, and paste it here.",
            "Name it, so you know it among your connections.",
            "Try it.",
        ],
        _ => &["Paste the key and try it."],
    }
}

/// What a server needs, on the computer it runs on or from a device across the Wi-Fi.
fn server_words(p: &Provider, away: bool) -> &'static str {
    match (p.id, away) {
        (_, true) => {
            "The address of the computer running the server, on your Wi-Fi, up to /v1, and a key if it asks for one."
        }
        ("ollama", false) => {
            "Install Ollama, then pull a model that can call tools (for example `ollama pull qwen3`). Ollama listens on this \
             computer by itself."
        }
        ("lmstudio", false) => {
            "In LM Studio, load a model and start the local server (Developer tab). It listens on port 1234."
        }
        (_, false) => "The server's address up to /v1, and a key if it asks for one.",
    }
}
