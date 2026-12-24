//! Test scores' Shootout section (`ShootoutAblationSection.kt`): what each thing Ai is handed with a hand is worth, on the deck
//! and the target Shootout is on. The person's newest blind answers are held out, and Ai judges each with everything and
//! without each piece. It says what it will spend and waits for the person's own press; its answers are never trials. The
//! asking is Shootout's (`shootout/ablation.rs`).

use neue_core::kotlin;
use neue_core::shootout::store::shootout_paths;
use neue_core::shootout::teach::judge_ablation::{self, AblationLog, HANDS, TOKENS_EACH, Variant};
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use crate::shell::{App, Held};
use crate::shootout::{self, Shootouts};

const RUN: &str = "ai:ablation:run";
const REALLY: &str = "ai:ablation:really";
const STOP: &str = "ai:ablation:stop";
const CANCEL: &str = "ai:ablation:cancel";

/// The section, over whatever Shootout is on.
#[derive(Default)]
pub struct Ablation {
    /// Whether Run was pressed, and what it will spend is on show.
    asking: bool,
    /// The runs kept for the deck and the target they were read for.
    kept: Option<(String, Option<AblationLog>)>,
}

impl Held for Ablation {
    fn make(_: &App) -> Self {
        Ablation::default()
    }
}

/// The deck and the target on Shootout's page; none before a deck is read there.
fn target(app: &App) -> Option<(String, Option<String>)> {
    let s = app.held::<Shootouts>()?;
    let stand = s.stand.as_ref()?;
    Some((s.deck(app)?.to_string(), s.opponent_id.clone().filter(|_| !stand.alone())))
}

/// Why a run cannot begin now, in words; none when it could.
fn problem(app: &App) -> Option<String> {
    match app.held::<Shootouts>() {
        Some(s) => s.compare_problem(app),
        None => shootout::judge_problem(app).or_else(|| Some("Open Shootout on a saved deck.".to_string())),
    }
}

/// The runs kept at `path` as they were just written, for the section when it is over them.
pub(crate) fn kept(app: &mut App, path: &str, log: AblationLog) {
    app.with(|section: &mut Ablation, _| {
        if section.kept.as_ref().is_some_and(|(of, _)| of == path) {
            section.kept = Some((path.to_string(), Some(log)));
        }
    });
}

/// The runs kept for what Shootout is on, read again as Test scores opens.
pub fn read(app: &mut App) {
    let kept = target(app).map(|(deck, opponent)| {
        let path = shootout_paths::ablation(&deck, opponent.as_deref());
        let text = app.folder.as_ref().and_then(|root| String::from_utf8(root.read(&path).ok()?).ok());
        (path, judge_ablation::decode(text.as_deref()))
    });
    app.with(|section: &mut Ablation, _| *section = Ablation { asking: false, kept });
}

/// The section, the `n`th of Test scores.
pub fn draw(kit: &Kit, app: &App, n: usize) -> Node {
    let own = Ablation::default();
    let section = app.held::<Ablation>().unwrap_or(&own);
    let name = &app.settings().ai.name;
    let title = format!("What helps {name} judge your Shootout hands");
    let title = kit.nu_text(&title, Role::Title, kit.colors.ink, Some(2), TextAlign::Left).weighted(1.0, true);
    let mut parts = vec![Node::row(kit.px(12.0), Bias::CENTER, vec![kit.label(&format!("{n:02}"), true), title])];
    let shootout = app.held::<Shootouts>().and_then(|s| Some((s, s.stand.as_ref()?)));
    match shootout {
        None => parts.push(kit.words("Open Shootout on a saved deck: this is measured on its hands.", false, false)),
        Some((s, stand)) => {
            let against = stand.opponent.as_ref().map_or("the deck alone".to_string(), |of| format!("against {of}"));
            let about = format!(
                "{} \u{b7} {against}: your {HANDS} newest blind answers held out, each judged by {name} with everything it \
                 is handed and without each piece, on the connection in use.",
                s.deck_name
            );
            parts.push(kit.words(&about, false, false));
            section.measured(kit, app, &mut parts);
        }
    }
    let above = kit.px((tokens().grid.line * 2) as f32);
    Node::column(kit.px(6.0), Bias::START, parts)
        .outside(vec![Modifier::Padding(0, above, 0, 0), Modifier::FillMaxWidth])
}

impl Ablation {
    /// The newest run's scores, everything first, then Run and what it costs.
    fn measured(&self, kit: &Kit, app: &App, parts: &mut Vec<Node>) {
        // Another deck's runs are not this one's.
        let on = target(app).map(|(deck, opponent)| shootout_paths::ablation(&deck, opponent.as_deref()));
        let kept = self.kept.as_ref().filter(|(path, _)| Some(path) == on.as_ref()).and_then(|(_, log)| log.as_ref());
        let run = kept.and_then(|log| log.runs.last());
        let scores = run.map(judge_ablation::score).unwrap_or_default();
        if let Some(run) = run.filter(|_| !scores.is_empty()) {
            let model = run.model.as_deref().filter(|model| !kotlin::is_blank(model));
            let who = model.or(run.connection.as_deref()).unwrap_or("A connection");
            let failed = if run.failed > 0 { format!(", {} answers failed", run.failed) } else { String::new() };
            parts.push(kit.words(&format!("{who}, {} hands{failed}", run.hands.len()), false, true));
            let said = |score| kit.words(&judge_ablation::words(score), score.variant == Variant::Full, false);
            parts.extend(scores.iter().map(said));
        } else {
            parts.push(kit.words("Not run yet.", false, true));
        }
        let primary = ActionStyle { primary: true, ..ActionStyle::default() };
        let shootouts = app.held::<Shootouts>();
        if let Some((done, of)) = shootouts.and_then(Shootouts::compared) {
            let stop = kit.action("Stop", ActionStyle::default()).pressing(Press::new(STOP));
            let row = vec![kit.working("Judging", Some(&format!("{done} of {of} answers"))), stop];
            parts.push(Node::row(kit.px(10.0), Bias::CENTER, row));
        } else if self.asking {
            let judged = HANDS * Variant::ENTRIES.len();
            let tokens = judged * usize::try_from(TOKENS_EACH).unwrap_or(0) / 1000;
            let row = vec![
                kit.words(&format!("{judged} judged hands, about {tokens}k tokens."), false, false),
                kit.action("Run it", primary).pressing(Press::new(REALLY)),
                kit.action("Cancel", ActionStyle::default()).pressing(Press::new(CANCEL)),
            ];
            parts.push(Node::row(kit.px(10.0), Bias::CENTER, row));
        } else {
            let why = problem(app);
            let style = ActionStyle { disabled: why.is_some(), ..ActionStyle::default() };
            parts.push(kit.action("Run", style).pressing(Press::new(RUN).unless(why.is_some(), why.as_deref())));
        }
        parts.extend(shootouts.and_then(Shootouts::compare_trouble).map(|why| kit.words(why, false, true)));
        let about = "Only when you press Run. Its answers are kept apart from your trials: they move no rating and no trust. A \
                     piece is worth keeping where leaving it out loses hands, and the p says how likely that split is by \
                     chance.";
        parts.push(kit.words(about, false, true));
    }
}

/// A press on something of the section's. Whether it was.
pub fn chose(app: &mut App, name: &str) -> bool {
    let asks = match name {
        RUN => problem(app).is_none(),
        REALLY | CANCEL | STOP => false,
        _ => return false,
    };
    app.with(|section: &mut Ablation, _| section.asking = asks);
    if name == REALLY {
        app.with(|s: &mut Shootouts, app| s.compare_judging(app));
    } else if name == STOP {
        app.with(|s: &mut Shootouts, _| s.stop_comparing());
    }
    true
}
