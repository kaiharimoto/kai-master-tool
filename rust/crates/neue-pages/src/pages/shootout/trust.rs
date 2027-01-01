//! How far Ai is trusted on this matchup, and the rubric it is handed (`ShootoutTrustView.kt`): every number read from the
//! answers kept, and every one opens its hands.

use neue_core::ai::memory::ai_memory;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::kotlin::{is_blank, trim};
use neue_core::prep::pct;
use neue_core::shootout::bench::shootout_results::Behind;
use neue_core::shootout::bench::shootout_trust::TrustReport;
use neue_core::shootout::bench::shootout_trust_words as said;
use neue_core::shootout::bench::shootout_words as words;
use neue_core::shootout::store::shootout_log::TrustSettings;
use neue_core::shootout::teach::rubric;
use neue_core::shootout::teach::trust::{BARS, KindTrust};
use neue_kit::kit::Kit;
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use neue_kit::tokens::tokens;

use super::{GOES, OPENS, PLAIN, PRIMARY, Sheet, Shootout, charts, results, teach};
use crate::ai::interview;
use crate::library::fixed;
use crate::parts::{self, Writing, Wrote};
use crate::shell::{After, App, Dialog, Drawn, Field, Menu, Row, Stands};
use crate::shootout::Shootouts;

const SOLO: &str = "trust:solo:";
const BAR: &str = "trust:bar";
const SURE: &str = "trust:sure";
const DETAILS: &str = "trust:details";

/// `SURE`: how sure may count from.
const SURE_FROM: [f64; 3] = [0.7, 0.8, 0.9];

/// The columns of the kinds of hand, and about how wide "your bar" is, in dp.
const NUMBER: f32 = 96.0;
const WIDE: f32 = 160.0;
const STATE: f32 = 250.0;
const BAR_WORD: f32 = 56.0;

/// The panel opened, and read afresh; the one open already stays.
pub(super) fn open(s: &mut Shootouts, app: &mut App) {
    s.read_trust();
    let title = Trust::default().title(app);
    if !app.dialogs().any(|dialog| dialog.title(app) == title) {
        app.open_dialog(Trust::default());
    }
}

/// `TrustDialog`.
#[derive(Default)]
pub(super) struct Trust {
    /// The data, its certainty and what its answers moved, folded until asked for.
    details: bool,
}

/// "against Them", or on its own.
fn against(s: &Shootouts) -> String {
    s.opponent_name().map_or_else(|| "on its own".to_string(), |name| format!("against {name}"))
}

impl Dialog for Trust {
    fn stands(&self) -> Stands {
        Stands::Page
    }

    fn title(&self, _: &App) -> String {
        "Trust".into()
    }

    fn describes(&self, app: &App) -> Option<String> {
        let s = app.held::<Shootouts>()?;
        Some(format!(
            "Which kinds of hand {} may judge for you on {} {}, measured only on hands it never learned from.",
            app.assistant(),
            s.deck_name,
            against(s)
        ))
    }

    fn width(&self) -> f32 {
        880.0
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let page = Shootout::default();
        let sheet = Sheet::of(kit, app, &page)?;
        let settings = sheet.s.trusts();
        let report = sheet.s.teach.trust.as_ref();
        let mut form = vec![report.map_or_else(
            || kit.working("Reading every answer kept", None),
            |r| sheet.medium(&said::headline(&r.state, sheet.name), Some(4)),
        )];
        let about = format!("{} judges the open kinds alone, a share of them back to you blind", sheet.name);
        form.push(
            sheet.labelled("Judging alone", vec![sheet.quiet(&about), sheet.switch(settings.solo, "Judging alone")]),
        );
        if let Some(r) = report {
            form.extend(sheet.trusted(r, settings, self.details));
        }
        Some(sheet.form(form))
    }

    fn keeps(&self) -> Option<DeskAction> {
        Some(DeskAction::ShootoutTrust)
    }

    fn chose_at(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> After {
        if let Some(on) = results::stands_on(name) {
            results::list(app, on);
            return After::Stays;
        }
        if let Some(on) = name.strip_prefix(SOLO) {
            set(app, |settings| TrustSettings { solo: on == "on", ..settings });
            return After::Stays;
        }
        match name {
            BAR => {
                app.menu = Some(menu(
                    app,
                    ("trustbar", drawn.under_choice(name)),
                    &BARS,
                    |s| s.bar,
                    |s, bar| TrustSettings { bar, ..s },
                ));
            }
            SURE => {
                app.menu = Some(menu(
                    app,
                    ("trustsure", drawn.under_choice(name)),
                    &SURE_FROM,
                    |s| s.sure,
                    |s, sure| TrustSettings { sure, ..s },
                ));
            }
            DETAILS => self.details = !self.details,
            _ => {}
        }
        After::Stays
    }
}

/// The gate's settings changed, when that changes any.
fn set(app: &mut App, change: impl FnOnce(TrustSettings) -> TrustSettings) {
    app.with(|s: &mut Shootouts, app| {
        let next = change(s.trusts());
        if next != s.trusts() {
            s.set_trust(app, next);
        }
    });
}

fn menu(
    app: &App,
    (name, at): (&str, (f32, f32)),
    options: &[f64],
    now: impl Fn(TrustSettings) -> f64,
    with: fn(TrustSettings, f64) -> TrustSettings,
) -> Menu {
    let now = app.held::<Shootouts>().map(|s| now(s.trusts()));
    let rows = options.iter().map(|of| {
        let of = *of;
        Row::new(pct(of), pct(of), move |app: &mut App| set(app, |settings| with(settings, of))).chosen(now == Some(of))
    });
    Menu::new(name, at, rows.collect())
}

impl Sheet<'_> {
    /// `Form`: a dialog's parts, a line apart.
    pub fn form(&self, parts: Vec<Node>) -> Node {
        self.column(tokens().grid.line as f32, parts)
    }

    /// `Labelled`: a part of a form, its name above.
    pub fn labelled(&self, label: &str, inside: Vec<Node>) -> Node {
        self.column(0.0, std::iter::once(self.kit.label(label, false)).chain(inside).collect())
    }

    /// `Toggle`: On and Off, the one not in force to be pressed.
    fn switch(&self, on: bool, name: &str) -> Node {
        let words = [(true, "On", "Turn on"), (false, "Off", "Turn off")].map(|(state, word, does)| {
            let press = Press {
                label: Some(name.to_string()),
                ..Press::new(format!("{SOLO}{}", if state { "on" } else { "off" })).told(format!("{word}, {name}"))
            };
            let press = if state == on { press } else { press.caption(does) };
            self.kit.chosen_word(word, state == on, state == on).pressing(press)
        });
        let row = self.kit.across(0, words.into());
        row.outside(vec![Modifier::Describes(name.to_string()), self.kit.flush_start()])
    }

    /// `SettingRow`: a setting of the gate and its one line of why.
    fn setting(&self, control: Node, help: &str) -> Node {
        if self.phone {
            self.column(6.0, vec![control, self.quiet(help)])
        } else {
            self.row(12.0, vec![control, self.quiet(help).weighted(1.0, true)])
        }
    }

    /// `TrustBody`.
    fn trusted(&self, r: &TrustReport, settings: TrustSettings, details: bool) -> Vec<Node> {
        let bar = settings.bar;
        let mut form = Vec::new();
        // The person is the ceiling: said in Medium when it caps the bar, since then no kind may ever open.
        form.extend(
            r.state.self_agree.map(|own| self.kit.words(&said::ceiling(own, r.state.repeats, bar), own < bar, false)),
        );
        let mut kinds = vec![self.quiet(&said::kind_help(self.name))];
        if !self.phone {
            kinds.push(self.scale(bar));
        }
        kinds.extend(said::ordered(&r.state.kinds).into_iter().map(|k| self.kind(k, bar)));
        form.push(self.labelled("Kinds of hand", kinds));
        for (label, name, value, help) in [
            ("Your bar", BAR, settings.bar, said::bar_help(self.name)),
            ("Sure from", SURE, settings.sure, said::sure_help(self.name)),
        ] {
            let press = Press::new(name).caption(format!("Choose the {label}"));
            let control = self.kit.choice_menu(&pct(value));
            let control = control.outside(vec![Modifier::Describes(label.into()), Modifier::Press(press)]);
            form.push(self.labelled(label, vec![self.setting(control, &help)]));
        }
        let missed = r.state.audits.iter().filter(|a| !a.agrees).count();
        let mut audits = vec![self.words(&format!(
            "{} of {}'s solo hands came back to you blind; {missed} missed. Two misses beyond what a kind's range allows \
             close it until it is earned again.",
            r.state.audits.len(),
            self.name
        ))];
        let closed = r.state.kinds.iter().filter(|k| k.closed_at.is_some());
        audits.extend(closed.map(|k| self.words(&format!("Closed by its audits: {}.", k.kind.words()))));
        form.push(self.labelled("Audits", audits));
        let turn =
            if details { "Hide the details" } else { "Details: the data, its certainty, what its answers moved" };
        form.push(self.flush(self.act(turn, PLAIN, DETAILS)));
        if details {
            form.extend(self.details(r));
        }
        form
    }

    /// `ScaleHead`: the bars' scale once over the rows, 50 % to 100 %, and the tick that is the person's bar.
    fn scale(&self, bar: f64) -> Node {
        let kit = self.kit;
        let x = WIDE * ((bar - 0.5) / 0.5).clamp(0.0, 1.0) as f32;
        let from = (x - BAR_WORD / 2.0).clamp(0.0, WIDE - BAR_WORD);
        let (wide, tall) = (self.px(WIDE), self.px(30.0));
        let at = |bias: (Bias, Bias), node: Node| {
            Node::stack(bias, vec![node]).outside(vec![Modifier::Width(wide), Modifier::Height(tall)])
        };
        let own = kit.label("your bar", false).outside(vec![Modifier::Padding(self.px(from), 0, 0, 0)]);
        let scale = vec![
            at((Bias::START, Bias::START), kit.label("50%", true)),
            at((Bias::END, Bias::START), kit.label("100%", true)),
            at((Bias::START, Bias::END), own),
        ];
        let room = |dp: f32| Node::space().with(Modifier::Width(self.px(dp)));
        let row = vec![
            Node::space().weighted(1.0, true),
            room(NUMBER),
            Node::stack((Bias::START, Bias::START), scale),
            room(STATE),
        ];
        self.row(12.0, row).outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, self.px(6.0), 0, 0)])
    }

    /// `KindRow`: a kind of hand, how often Ai agrees with its range, and whether it is open and why not.
    fn kind(&self, k: &KindTrust, bar: f64) -> Node {
        let kit = self.kit;
        let of = |audits| Behind::Kind(k.kind.key(), audits);
        let number = k.share().map_or_else(
            || kit.label("–", true),
            |share| {
                self.number(&format!("{} of {}", pct(share), k.pairs as i64), "The hands behind it", false, &of(false))
            },
        );
        let agrees = Node::space()
            .outside(vec![Modifier::Height(self.px(14.0)), charts::agreement_bar(kit, k.range, k.sure_range, bar)]);
        let mut state = vec![kit.label(said::status(k), !k.open)];
        state.extend(said::reason(k, bar).map(|why| self.lines(&why, true, 1)));
        let state = self.row(8.0, state);
        let words = teach::sentence(k.kind);
        let mut page = Vec::new();
        if self.phone {
            page.push(self.lines(&words, false, 2));
            page.push(self.row(12.0, vec![number, agrees.weighted(1.0, true)]));
            page.push(state);
        } else {
            let number = Node::stack((Bias::START, Bias::START), vec![number]).with(Modifier::Width(self.px(NUMBER)));
            let row = vec![
                self.lines(&words, false, 1).weighted(1.0, true),
                number,
                agrees.outside(vec![Modifier::Width(self.px(WIDE))]),
                state.outside(vec![Modifier::Width(self.px(STATE))]),
            ];
            page.push(self.row(12.0, row));
        }
        if k.audits > 0 {
            let words = format!("{} audit{} · {} missed", k.audits, if k.audits == 1 { "" } else { "s" }, k.misses);
            page.push(self.flush(self.act(&words, GOES, results::behind(&of(true)))));
        }
        let down = self.px(tokens().grid.unit as f32);
        self.column(0.0, page).outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, down, 0, down)])
    }

    /// `Details`: the data, Ai's certainty and what its answers moved, in words.
    fn details(&self, r: &TrustReport) -> Vec<Node> {
        let name = self.name;
        let mut data =
            vec![self.words(&said::share_words(r, name)), self.words(&format!("{name}: {}.", said::lean(r.ai_lean)))];
        data.extend(r.seen_lean.map(|lean| {
            let weight = fixed(r.seen_weight.unwrap_or(0.0), 1);
            let lean = said::lean(lean);
            self.words(&format!(
                "Your answers after seeing {name}'s: {lean}. One of them is worth {weight} of a blind one."
            ))
        }));
        let seen = &r.state.seen;
        if let (Some(after), Some(blind)) = (seen.same_seen, seen.same_blind) {
            data.push(self.words(&format!(
                "Seeing its answer first, you give that very answer about {} times; blind, about {}.",
                words::in_ten(after),
                words::in_ten(blind)
            )));
        }
        let mut form = vec![self.labelled("The data", data)];
        let certain = &r.state.calibration;
        if certain.n > 0 {
            let bins = certain.bins.iter().filter(|b| b.n > 0).map(|b| self.words(&said::certainty_bin(b)));
            form.push(self.labelled(
                "Its certainty",
                std::iter::once(self.words(&said::certainty(certain))).chain(bins).collect(),
            ));
        }
        form.push(self.labelled(&format!("What {name}'s answers moved"), self.moved(r)));
        form
    }

    /// `MovedRows`: each card's worth with Ai's answers and without them, the largest change first.
    fn moved(&self, r: &TrustReport) -> Vec<Node> {
        let name = self.name;
        if r.moved.is_empty() {
            return vec![self.words(&format!("Nothing yet: no answer of {name}'s is in the ratings."))];
        }
        let mut rows = vec![self.quiet(&format!(
            "Each card's worth per copy with {name}'s answers and without them, in points. A change past the card's own \
             range without them is marked for a look."
        ))];
        rows.extend(r.moved.iter().take(8).map(|m| {
            let of = Behind::Card(m.card, m.stratum);
            let look = m.flagged().then(|| self.kit.label("Look", false)).into_iter().collect();
            let row = vec![
                self.lines(&self.numbered(m.card), false, 1).weighted(1.0, true),
                self.lines(words::stratum(m.stratum), true, 1),
                self.number(&words::points(m.with.value), "Its hands", false, &of),
                self.lines(&format!("without {}", words::points(m.without.value)), true, 1),
                Node::stack((Bias::START, Bias::START), look).with(Modifier::Width(self.px(40.0))),
            ];
            self.row((tokens().grid.unit * 3) as f32, row)
        }));
        let all = self.act(&format!("Every answer of {name}'s"), GOES, results::behind(&Behind::Ai));
        rows.push(self.flush(all));
        rows
    }
}

const REMOVE: &str = "rubric:remove:";
/// A theme's latest note made a rule, by its place.
const TURN: &str = "rubric:turn:";
const DRAFT: &str = "rubric:draft";
const ADD: &str = "rubric:add";
const DONE: &str = "rubric:done";
const INTERVIEW: &str = "rubric:interview";

/// How often a word comes back before its notes are offered as a rule, and how many are.
const THEMES: (usize, usize) = (3, 5);

/// `RubricDialog`: how the person judges this matchup, in rules.
#[derive(Default)]
pub(super) struct Rubric {
    draft: String,
    writing: Option<Writing>,
}

/// The rules as the rubric has them.
fn rules(s: &Shootouts) -> Vec<String> {
    s.teach.rubric.as_deref().map(|text| ai_memory::parse(text).entries).unwrap_or_default()
}

fn themes(s: &Shootouts) -> Vec<rubric::Theme> {
    let notes = s.log.as_ref().map(|log| log.notes.as_slice()).unwrap_or_default();
    rubric::recurring(notes, THEMES.0, THEMES.1)
}

impl Rubric {
    fn add(&mut self, app: &mut App) {
        let rule = trim(&self.draft).to_string();
        if !is_blank(&rule) {
            app.with(|s: &mut Shootouts, app| s.rule(app, &rule, true));
            self.draft = String::new();
            self.writing = None;
        }
    }

    fn wrote(&mut self, app: &mut App, input: &crate::desk::Input<'_>) -> bool {
        let Some(writing) = &mut self.writing else { return false };
        match writing.takes(input) {
            Wrote::Nothing => return false,
            Wrote::Moved => {}
            Wrote::Done => self.add(app),
            Wrote::Changed => self.draft = writing.field.text().to_string(),
        }
        true
    }
}

impl Dialog for Rubric {
    fn stands(&self) -> Stands {
        Stands::Page
    }

    fn title(&self, _: &App) -> String {
        "Rubric".into()
    }

    fn describes(&self, app: &App) -> Option<String> {
        let s = app.held::<Shootouts>()?;
        Some(format!(
            "How you judge {} {}, in rules {} is handed with every hand. Written in the interview and from your notes; yours \
             to change.",
            s.deck_name,
            against(s),
            app.assistant()
        ))
    }

    fn width(&self) -> f32 {
        720.0
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let page = Shootout::default();
        let sheet = Sheet::of(kit, app, &page)?;
        let unit = tokens().grid.unit as f32;
        let entries = rules(sheet.s);
        let mut inside = Vec::new();
        if entries.is_empty() {
            inside.push(sheet.quiet(
                "No rules yet. The interview writes them with you; a note that keeps coming back can become one.",
            ));
        }
        inside.extend(entries.iter().enumerate().map(|(i, entry)| {
            let is = Is::a(What::Button).called(format!("Remove: {entry}"));
            let remove = sheet.act("Remove", PLAIN, format!("{REMOVE}{i}")).is(is);
            let row = vec![sheet.words(entry).weighted(1.0, true), remove];
            sheet.row(unit * 3.0, row).with(Modifier::FillMaxWidth)
        }));
        let (said, caret) = parts::written(self.writing.as_ref(), DRAFT, &self.draft);
        let field = kit.field_typed(said, Some("A rule of yours"), "In a line", caret, None);
        let field = field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(DRAFT))]).named(DRAFT);
        let add = sheet.act_unless("Add rule", PLAIN, ADD, is_blank(&self.draft), Some("Write a rule first"));
        let mut form = vec![
            sheet.labelled("Rules", inside),
            Node::row(kit.px(unit * 2.0), Bias::END, vec![field.weighted(1.0, true), add]),
        ];
        let themes = themes(sheet.s);
        if !themes.is_empty() {
            let down = kit.px(unit);
            let one = |(i, theme): (usize, &rubric::Theme)| {
                let head = sheet.medium(&format!("“{}” · {}", theme.word, words::hands(theme.notes.len())), Some(1));
                let turn = sheet.act("Turn the latest into a rule", PLAIN, format!("{TURN}{i}"));
                let mut part = vec![sheet.row(unit * 3.0, vec![head.weighted(1.0, true), turn])];
                let last = &theme.notes[theme.notes.len().saturating_sub(3)..];
                part.extend(last.iter().map(|note| sheet.lines(&note.text, true, 2)));
                sheet.column(0.0, part).outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, down, 0, down)])
            };
            form.push(sheet.labelled("From your notes", themes.iter().enumerate().map(one).collect()));
        }
        Some(sheet.form(form))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        let interview = neue_kit::kit::ActionStyle { opens: OPENS.opens, ..PRIMARY };
        vec![
            kit.action("Done", PLAIN).pressing(Press::new(DONE)),
            kit.action("Start the interview", interview).pressing(Press::new(INTERVIEW)),
        ]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        self.writing = None;
        let at = |prefix: &str| name.strip_prefix(prefix).and_then(|at| at.parse::<usize>().ok());
        if let Some(at) = at(REMOVE) {
            app.with(|s: &mut Shootouts, app| {
                if let Some(entry) = rules(s).get(at) {
                    s.rule(app, entry, false);
                }
            });
        } else if let Some(at) = at(TURN) {
            app.with(|s: &mut Shootouts, app| {
                // The first of the latest, as `maxBy` has it.
                let latest = themes(s).get(at).and_then(|theme| {
                    theme.notes.iter().rev().max_by_key(|note| note.at).map(|note| note.text.clone())
                });
                if let Some(text) = latest {
                    s.rule(app, &text, true);
                }
            });
        } else {
            match name {
                DRAFT => self.writing = Some(Writing::new(DRAFT, &self.draft, false)),
                ADD => self.add(app),
                DONE => return After::Closes,
                INTERVIEW => {
                    interview::start(app);
                    return After::Closes;
                }
                _ => {}
            }
        }
        After::Stays
    }

    fn typed(&mut self, app: &mut App, words: &str) -> bool {
        self.wrote(app, &crate::desk::Input::Typed(words))
    }

    fn key(&mut self, app: &mut App, key: &str) -> bool {
        self.wrote(app, &crate::desk::Input::Key(key, false, false, false))
    }

    fn said(&mut self, app: &mut App, words: &str) -> bool {
        self.wrote(app, &crate::desk::Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }
}
