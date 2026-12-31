//! R6.5b's Heavy Swarm lanes, in the shapes `ParitySwarm.kt` wrote Kotlin's answers: `swarm-campaign`, `swarm-rate` and
//! `swarm-measure`.

use std::collections::HashMap;

use crate::sums::hex_text;
use neue_core::ai::brain::brain_items::BrainState;
use neue_core::ai::brain::sleep::sleep::BrainView;
use neue_core::ai::playbook::playbook::Playbook;
use neue_core::ai::swarm::campaign::{self, Campaign, EffectsBudget, QuietHours, RouteStep};
use neue_core::ai::swarm::campaign_decisions::{self as decisions, Ended};
use neue_core::ai::swarm::campaign_log::{self, CampaignEntry, CampaignView, UnitView, kinds};
use neue_core::ai::swarm::effects_plan::{self, Written};
use neue_core::ai::swarm::failover::{self, Choice as Chosen, Conn, Out, for_review};
use neue_core::ai::swarm::gap_board::{self, GapBoard};
use neue_core::ai::swarm::keep::draft::{self, Draft};
use neue_core::ai::swarm::keep::keep_journal::{JournalEntry, JournalOutcome};
use neue_core::ai::swarm::keep::keeper_verdict;
use neue_core::ai::swarm::measure::gate_ledger::{self, Found, GateEntry, Question};
use neue_core::ai::swarm::measure::sealed_exam::{self, Sitting};
use neue_core::ai::swarm::measure::three_way;
use neue_core::ai::swarm::plan_admit::{self, Bounds, Item};
use neue_core::ai::swarm::rate::allocation::{self, Choice, Inputs, Planned, UnitResult};
use neue_core::ai::swarm::rate::competency::{self, Rating, Reading};
use neue_core::ai::swarm::rate::parts::{self, FIELD, LINES, MATCHUP, Part, Starter, WebDeck};
use neue_core::ai::swarm::rate::teach_back::{self, Position};
use neue_core::ai::swarm::rests::{self, Look};
use neue_core::ai::swarm::start_orders::{self, Row};
use neue_core::ai::swarm::steer;
use neue_core::ai::swarm::{check_backoff, swarm_paths, swarm_recheck};
use neue_core::ai::tool_spec::{ToolSpec, schema_text};
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::kotlinx::{self, Config, Set, Typed};
use neue_core::stored::generated::AiConnection;
use serde_json::{Value, json};

use crate::course::{field, flag, int, list, long, maybe, text, word, words};
use crate::guide::object_of;
use neue_parity::double_bits as double;

/// `Json { ignoreUnknownKeys = true }`, as the exporter reads and writes.
const PLAIN: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

pub(crate) fn held(t: &str) -> String {
    format!("{} {}", hex_text(t), kotlin::length(t))
}

pub(crate) fn unasked(op: &str) -> ! {
    panic!("no such question: {op}")
}

pub(crate) fn from_text<T: Typed>(t: &str) -> T {
    kotlinx::decode(t, &PLAIN).unwrap_or_else(|e| panic!("{e}: {t}"))
}

pub(crate) fn plain<T: Typed>(v: &T) -> String {
    kotlinx::encode(v, &PLAIN).expect("written")
}

/// Every text of a list, read as one of a class.
pub(crate) fn each<T: Typed>(input: &Value, key: &str) -> Vec<T> {
    words(input, key).iter().map(|t| from_text(t)).collect()
}

/// A double the fixture holds as its bits.
pub(crate) fn number(v: &Value) -> f64 {
    let bits = v["bits"].as_str().unwrap_or_else(|| panic!("no double: {v}"));
    f64::from_bits(u64::from_str_radix(bits, 16).expect("bits"))
}

pub(crate) fn whole(v: &Value) -> i64 {
    v.as_i64().unwrap_or_else(|| panic!("no whole number: {v}"))
}

pub(crate) fn small(v: &Value) -> i32 {
    i32::try_from(whole(v)).expect("an Int")
}

pub(crate) fn pairs<T>(input: &Value, key: &str, of: impl Fn(&Value) -> T) -> Vec<(String, T)> {
    list(input, key).iter().map(|p| (word(&p[0]), of(&p[1]))).collect()
}

pub(crate) fn objects(texts: &[String]) -> Vec<Object> {
    texts.iter().map(|t| object_of(t)).collect()
}

/// The desk's day of a moment, as the exporter names one.
pub(crate) fn day(at: i64) -> String {
    format!("day {}", at / 1_000)
}

// ---- swarm-campaign --------------------------------------------------------------------------------------------------

fn unit(u: &UnitView) -> Value {
    json!([
        u.unit,
        u.kind,
        u.part,
        u.target,
        u.state,
        u.connection,
        u.crew,
        u.drafts,
        u.handovers,
        u.queued_at,
        u.ended_why,
        u.task,
        u.draft,
    ])
}

fn sorted_words(xs: &[&str]) -> Vec<String> {
    sorted(&xs.iter().map(ToString::to_string).collect::<Vec<_>>())
}

fn sorted(xs: &[String]) -> Vec<String> {
    let mut xs = xs.to_vec();
    xs.sort();
    xs
}

fn view(v: &CampaignView) -> Value {
    let mut spent: Vec<_> = v.spent.iter().collect();
    spent.sort_by_key(|(d, _)| *d);
    let mut unpriced: Vec<_> = v.unpriced.iter().map(|(d, on)| (d, sorted(on))).collect();
    unpriced.sort();
    let ids = |us: Vec<&UnitView>| us.iter().map(|u| u.unit.clone()).collect::<Vec<_>>();
    json!({
        "state": v.state,
        "cycle": v.cycle,
        "units": v.units.iter().map(unit).collect::<Vec<_>>(),
        "spent": spent.iter().map(|(d, x)| json!([d, double(**x)])).collect::<Vec<_>>(),
        "unpriced": unpriced,
        "warned": sorted(&v.warned),
        "ids": [ids(v.queued().collect()), ids(v.running().collect()), ids(v.ended().collect())],
    })
}

fn logged(t: &str) -> Value {
    let read = campaign_log::read(Some(t));
    let v = campaign_log::fold(&read, &day);
    let marks = steer::marks(&read);
    let lines = |t: &str| vec![(format!("{t}-a"), 400), (format!("{t}-b"), 3_000), ("both".to_string(), 1_000)];
    let texts: String = read.iter().map(|e| campaign_log::line(e).expect("a line")).collect();
    let pulls = ["lines", "plan", "line-1", "nothing"]
        .iter()
        .flat_map(|t| [0, 3, 9].map(|cycle| double(steer::multiplier(&marks, t, cycle))));
    let warn = ["day 0", "day 1", "day 2"].iter().flat_map(|d| {
        [0.0, 150.0, 1_000.5].map(|l| {
            let r = failover::warn_read(&v, d, l);
            json!([failover::warn_words(&r), r.over(), failover::warn_notify(&r, &v)])
        })
    });
    let running: Vec<&UnitView> = v.running().collect();
    let at_work = ["u1".to_string(), "d-2".to_string()];
    let again: Vec<&str> = decisions::requeue(&running, &at_work).iter().map(|u| u.unit.as_str()).collect();
    let on = ["a".to_string(), "b".to_string()];
    let restore = v.units.iter().flat_map(|u| [true, false].map(|ok| failover::resumes(u, &v, &on, ok)));
    json!({
        "lines": held(&texts),
        "next": campaign_log::next(&read),
        "view": view(&v),
        "marks": marks.iter().map(|m| json!([m.n, m.target, m.mark, m.words, m.cycle, m.at])).collect::<Vec<_>>(),
        "pulls": pulls.collect::<Vec<_>>(),
        "wrong": [steer::recheck_first(&marks), steer::wrong_lines(&marks, &lines)],
        "warn": warn.collect::<Vec<_>>(),
        "requeue": again,
        "restore": restore.collect::<Vec<_>>(),
    })
}

fn failure(input: &Value) -> Value {
    let t = text(input, "text");
    let e = decisions::ended(t, flag(input, "own"), field(input, "since").as_i64(), long(input, "now"));
    let spent = Ended { spent: true, ..e };
    json!([
        e.status,
        e.waited_ms,
        e.own_budget,
        e.key_refused,
        e.busy,
        e.limited(),
        decisions::outage(&e).map(Out::name),
        decisions::retry_later(&e),
        decisions::pauses(t),
        decisions::outage(&spent).map(Out::name),
        decisions::why(Some(t)),
        decisions::status(t),
    ])
}

fn choose(input: &Value) -> Value {
    let order: Vec<RouteStep> = each(input, "order");
    let conn = |c: AiConnection| Conn { id: c.id, provider: c.provider, model: c.model };
    let conns: Vec<Conn> = each::<AiConnection>(input, "connections").into_iter().map(conn).collect();
    let no = words(input, "no");
    match failover::choose(&order, &conns, &words(input, "out"), flag(input, "blind"), &|c| !no.contains(&c.id)) {
        Chosen::On { index, step, conn, skipped } => {
            json!([index, plain(&step), conn.id, conn.provider, conn.model, skipped])
        }
        Chosen::Wait { why, skipped } => json!([why, skipped]),
    }
}

fn drafts(input: &Value) -> Vec<Draft> {
    words(input, "drafts").iter().map(|t| draft::read(Some(t)).expect("a draft")).collect()
}

fn rows(input: &Value) -> Vec<Row> {
    let row = |r: &Value| Row { connection: word(&r[0]), on: r[1] == json!(true), model: word(&r[2]) };
    list(input, "rows").iter().map(row).collect()
}

fn told_rows(rows: &[Row]) -> Value {
    rows.iter().map(|r| json!([r.connection, r.on, r.model])).collect()
}

fn recheck(input: &Value) -> Value {
    let mut v = BrainView::new(from_text::<Playbook>(text(input, "book")));
    let checked = words(input, "checked");
    v.states = v
        .book
        .entries
        .iter()
        .map(|p| format!("p:{}", p.id))
        .map(|id| {
            let state = if checked.contains(&id) { BrainState::Checked } else { BrainState::Stale };
            (id, state)
        })
        .collect();
    v.marks.pinned = Set(words(input, "pinned"));
    let (ids, later) = swarm_recheck::plan(&v);
    json!([ids, later])
}

fn campaign_constants() -> Value {
    let all = [Out::Limit, Out::Spent, Out::Key, Out::Person, Out::Refused];
    let stands = all.iter().flat_map(|a| all.iter().map(|b| json!(failover::stands(&[*a, *b]).to_string())));
    let words = json!([
        kinds::MADE,
        kinds::CYCLE_BEGAN,
        kinds::BOARD,
        kinds::PARTS,
        kinds::PLANNED,
        kinds::ADMITTED,
        kinds::REFUSED,
        kinds::UNIT_QUEUED,
        kinds::UNIT_BEGAN,
        kinds::UNIT_ENDED,
        kinds::REQUEUED,
        kinds::HANDOVER,
        kinds::GATE_DECLARED,
        kinds::GATE_VERDICT,
        kinds::EXAM_SAT,
        kinds::STEER,
        kinds::PAUSED,
        kinds::RESUMED,
        kinds::STOPPED,
        kinds::SPENT,
        kinds::WARNED,
        kinds::RATED,
        kinds::FAILED,
        kinds::SPOT,
        campaign::START_WORDS,
        start_orders::ONE_MAKER,
        decisions::COULD_NOT_START,
        Out::Limit.words(),
        Out::Spent.words(),
        Out::Key.words(),
        Out::Person.words(),
        Out::Refused.words(),
        lasts(Out::Limit),
        lasts(Out::Spent),
        lasts(Out::Key),
        lasts(Out::Person),
        lasts(Out::Refused),
        failover::waits(&[("Tin".into(), Out::Limit), ("Zinc".into(), Out::Key)]),
        failover::nobody(&["Tin".into(), "Lead".into()], &[("Zinc".into(), Out::Spent)]),
        format!("{} {}", failover::gave_up(&failover::nobody(&[], &[])), failover::gave_up("failed: made up")),
        failover::stands_note("Lanterns", &[("Tin".into(), Out::Refused), ("Zinc".into(), Out::Key)]),
    ]);
    let Value::Array(mut words) = words else { return words };
    words.extend(stands);
    Value::Array(words)
}

fn lasts(out: Out) -> String {
    out.lasts().to_string()
}

fn swarm_campaign_values() -> Value {
    json!([
        double(campaign::DEFAULT_WARN),
        decisions::MAX_BACKOFF_MS,
        decisions::WHY_CHARS,
        check_backoff::BASE_MS,
        check_backoff::MOST_MS,
        failover::PATIENCE_MS,
        swarm_paths::ROOT,
        sorted_words(swarm_paths::BACKED_UP),
        [campaign_log::UNIT_QUEUED, campaign_log::UNIT_RUNNING, campaign_log::UNIT_ENDED, campaign_log::UNIT_CANCELLED],
        [campaign::RUNNING, campaign::PAUSED, campaign::STOPPED],
        [steer::PRIORITY, steer::DEEPER, steer::QUESTION, steer::WRONG, steer::ENOUGH, steer::LIFT],
    ])
}

/// `swarm-campaign`: a campaign, its log's fold, and what its loop decides.
#[allow(clippy::too_many_lines)]
pub fn swarm_campaign(input: &Value) -> Value {
    match text(input, "op") {
        "campaign" => {
            json!(campaign::read(maybe(input, "text")).map(|c| campaign::write(&c).expect("written")))
        }
        "log" => logged(text(input, "text")),
        "launch" => {
            let (state, made) = (text(input, "state"), text(input, "made"));
            json!(decisions::at_launch(state, made, "desk-1", flag(input, "lock")).name())
        }
        "failure" => failure(input),
        "why" => json!(decisions::why(maybe(input, "words"))),
        "backoff" => {
            let (n, tick) = (int(input, "n"), long(input, "tick"));
            let wait = check_backoff::wait_ms(n);
            let due = |now| check_backoff::due(n, tick, now);
            json!([decisions::backoff_ms(n, tick), wait, due(tick + wait), due(tick + wait - 1)])
        }
        "step" => {
            let (state, on, ai) = (text(input, "state"), flag(input, "on"), flag(input, "ai"));
            assert!(campaign::STATES.contains(&state), "a state");
            json!([decisions::may_step(state, on, ai), decisions::ends(state, on, ai)])
        }
        "quiet" => {
            let q = QuietHours { from: int(input, "from"), to: int(input, "to") };
            (-1..=24).map(|h| json!(q.quiet(h))).collect()
        }
        "out" => {
            let f: Vec<bool> = list(input, "flags").iter().map(|b| *b == json!(true)).collect();
            let out = failover::out(long(input, "waited"), f[2], f[1], f[0]);
            json!([out.map(Out::name), out.map(Out::words)])
        }
        "choose" => choose(input),
        "handover" => json!(failover::handover_brief(
            text(input, "brief"),
            &drafts(input),
            text(input, "required"),
            text(input, "from"),
            text(input, "why"),
        )),
        "backlog" => {
            let n = failover::waiting(&drafts(input));
            let within =
                |most| failover::writing_allowed(n, &Campaign { keep_backlog: most, ..Campaign::new("c", "d") });
            json!([n, failover::backlog_words(n, "a"), within(2), within(1)])
        }
        "review" => {
            let held = usize::try_from(long(input, "held")).expect("a count");
            let words = [campaign::RUNNING, campaign::PAUSED, campaign::STOPPED].map(|s| for_review::words(s, held));
            let turns = list(input, "logs").iter().map(|spell| {
                let kinds = spell.as_array().expect("a spell").iter().zip(1..);
                let log: Vec<CampaignEntry> =
                    kinds.map(|(kind, n)| campaign_log::entry(n, 1, kind.as_str().expect("a kind"), "")).collect();
                for_review::turn(&log, held)
            });
            json!([for_review::full(held), words, turns.collect::<Vec<_>>()])
        }
        "held" => json!(for_review::held(&drafts(input))),
        "orders" => {
            told_rows(&start_orders::default(&each::<AiConnection>(input, "connections"), maybe(input, "panel")))
        }
        "rows" => {
            let rows = rows(input);
            let steps: Vec<String> = start_orders::steps(&rows).iter().map(plain).collect();
            json!([steps, told_rows(&start_orders::only(&rows, text(input, "only")))])
        }
        "move" => {
            // A row above the first is none, as Kotlin's `at !in rows.indices`.
            let at = usize::try_from(int(input, "at")).unwrap_or(usize::MAX);
            told_rows(&start_orders::moved(&rows(input), at, isize::try_from(int(input, "by")).expect("small")))
        }
        "one-maker" => {
            json!(start_orders::one_maker(
                &each::<RouteStep>(input, "order"),
                &each::<AiConnection>(input, "connections")
            ))
        }
        "effects" => {
            let card = |c: &Value| effects_plan::Card { id: small(&c[0]), name: word(&c[1]), unblocks: small(&c[2]) };
            let cards: Vec<_> = list(input, "cards").iter().map(card).collect();
            let (b, w) = (list(input, "budget"), list(input, "written"));
            let budget = EffectsBudget { per_day: small(&b[0]), total: small(&b[1]), ..EffectsBudget::default() };
            let asked: Vec<i32> = list(input, "asked").iter().map(small).collect();
            let written = Written { today: small(&w[0]), total: small(&w[1]) };
            let next = effects_plan::next(&cards, &budget, written, &asked, flag(input, "allowed"));
            json!(next.iter().map(|c| c.id).collect::<Vec<_>>())
        }
        "effects-words" => {
            let d = field(input, "dollars");
            json!(effects_plan::words(3, 2, (!d.is_null()).then(|| number(d))))
        }
        "paths" => {
            let id = text(input, "id");
            json!([
                swarm_paths::dir(id),
                swarm_paths::campaign(id),
                swarm_paths::log(id),
                swarm_paths::journal(id),
                swarm_paths::gates(id),
                swarm_paths::deck_gates(id),
                swarm_paths::drafts(id),
                swarm_paths::draft(id, id),
            ])
        }
        "rel" => {
            let rel = text(input, "rel");
            json!([swarm_paths::campaign_of_log(rel), swarm_paths::backed_up(rel)])
        }
        "recheck" => recheck(input),
        "correction" => {
            let d = steer::correction(text(input, "words"), text(input, "target"), 7, "2026-12-05");
            let sources = d.sources.map(|s| s.iter().map(|s| json!([s.ref_, s.note])).collect::<Vec<_>>());
            let bare = d.cards.is_none() && d.steps.is_none() && d.why.is_none();
            let confidence = d.confidence.map(neue_core::ai::playbook::playbook::Confidence::word);
            json!([
                d.kind.map(neue_core::ai::playbook::playbook::Kind::word),
                d.title,
                d.body,
                sources,
                confidence,
                bare
            ])
        }
        "gain" => double(steer::gain(text(input, "mark"))),
        "fresh" => {
            let full = Config { encode_defaults: true, ..Config::DEFAULT };
            let kept = JournalEntry::new(1, 5, "c1", "u1", JournalOutcome::Kept);
            json!([
                kotlinx::encode(&Campaign::new("c1", "d1"), &full).expect("written"),
                kotlinx::encode(&RouteStep::new("a", "m"), &full).expect("written"),
                kotlinx::encode(&Draft::new("u1", "playbook:d1"), &full).expect("written"),
                kotlinx::encode(&kept, &full).expect("written"),
            ])
        }
        "constants" => campaign_constants(),
        "values" => swarm_campaign_values(),
        op => unasked(op),
    }
}

// ---- swarm-rate ------------------------------------------------------------------------------------------------------

pub(crate) fn part_of(v: &Value) -> Part {
    Part { id: word(&v[0]), kind: word(&v[1]), target: word(&v[2]), weight: number(&v[3]), words: word(&v[4]) }
}

fn part(p: &Part) -> Value {
    json!([p.id, p.kind, p.target, double(p.weight), p.words])
}

fn parts_of(input: &Value) -> Vec<Part> {
    list(input, "parts").iter().map(part_of).collect()
}

fn inputs(v: &Value) -> parts::Inputs {
    let deck =
        |d: &Value| WebDeck { id: word(&d[0]), name: word(&d[1]), share: number(&d[2]), mine: d[3] == json!(true) };
    parts::Inputs {
        deck: text(v, "deck").to_string(),
        web: list(v, "web").iter().map(deck).collect(),
        starters: list(v, "starters")
            .iter()
            .map(|s| Starter { id: word(&s[0]), name: word(&s[1]), share: number(&s[2]) })
            .collect(),
        decisions: pairs(v, "decisions", number),
        post_side: number(field(v, "post")),
        rulings_share: number(field(v, "rulings")),
        chapters: pairs(v, "chapters", word),
    }
}

pub(crate) fn ratings(input: &Value) -> Vec<(String, Rating)> {
    each::<Rating>(input, "ratings").into_iter().map(|r| (r.part.clone(), r)).collect()
}

fn choices(xs: &[Choice]) -> Value {
    xs.iter().map(|c| json!([c.part, c.part_kind, c.unit_kind, double(c.gain), c.why, c.planner])).collect()
}

fn choice_of(v: &Value) -> Choice {
    Choice {
        part: word(&v[0]),
        part_kind: word(&v[1]),
        unit_kind: word(&v[2]),
        gain: number(&v[3]),
        why: word(&v[4]),
        target: String::new(),
        planner: v[5] == json!(true),
    }
}

fn allocate(input: &Value) -> Value {
    let stuck = pairs(input, "stuck", word);
    let moves = |p: &Part, k: &str| !stuck.iter().any(|(id, kind)| *id == p.id && kind == k);
    let cycle: Vec<i32> = list(input, "cycle").iter().map(small).collect();
    let counts = |key: &str| pairs(input, key, small).into_iter().collect::<HashMap<_, _>>();
    let planned = |p: &Value| Planned { part: word(&p[0]), unit_kind: word(&p[1]), target: word(&p[2]) };
    let i = Inputs {
        marks: pairs(input, "marks", number).into_iter().collect(),
        busy: counts("busy"),
        unread: counts("unread"),
        planned: list(input, "planned").iter().map(planned).collect(),
        paused_kinds: words(input, "paused"),
        writing: flag(input, "writing"),
        moves: &moves,
        cycle_lanes: cycle[0],
        starved_this_cycle: cycle[1],
        planned_this_cycle: cycle[2],
        chosen_this_cycle: counts("chosen"),
        resting: words(input, "resting"),
        ..Inputs::new(
            parts_of(input),
            ratings(input).into_iter().collect(),
            each::<UnitResult>(input, "results"),
            words(input, "runnable"),
        )
    };
    choices(&allocation::choose(&i, int(input, "lanes")))
}

fn resting(input: &Value) -> Value {
    let (parts, log) = (parts_of(input), each::<CampaignEntry>(input, "log"));
    let (drafts, journal) = (drafts(input), each::<JournalEntry>(input, "journal"));
    let look = Look::new(&log, &drafts, &journal, text(input, "print"), long(input, "now"));
    let turns: Vec<Value> =
        rests::turns(&parts, &look).iter().map(|e| json!([e.kind, e.part, e.target, e.why, e.at])).collect();
    let (now, waits) = (rests::now(&parts, &look), rests::waiting(&parts, &log, &drafts));
    let runnable = words(input, "runnable");
    let runnable: Vec<&str> = runnable.iter().map(String::as_str).collect();
    let known = |c: &str| c.contains("Fox").then(|| c.to_uppercase());
    let worked = parts.iter().filter(|p| [LINES, FIELD, MATCHUP].contains(&p.kind.as_str()));
    let shown: Vec<String> = worked.map(|p| held(&rests::shown(&p.id, &log, &drafts, &known))).collect();
    json!([
        turns,
        now,
        rests::all(&parts, &now, &runnable),
        rests::again(&now, &log, long(input, "now")),
        rests::again(&now, &log, long(input, "now") + rests::DAY_MS),
        rests::page(campaign::RUNNING, 20, &log),
        rests::page(campaign::RUNNING, 1, &log),
        rests::page(campaign::PAUSED, 20, &log),
        waits,
        rests::words(&waits, &now),
        shown,
        rests::print("deck-2", &parts),
        rests::note("Lanterns", &now, now.len() > 1)
    ])
}

fn board(input: &Value) -> Value {
    let b = GapBoard {
        parts: gap_board::rows(&parts_of(input), &ratings(input)),
        queue: list(input, "queue").iter().map(choice_of).collect(),
        blocked_cards: words(input, "blocked"),
        rebase: list(input, "rebase").iter().map(small).collect(),
        behind: words(input, "behind"),
    };
    let weakest: Vec<&str> = b.weakest(5).iter().map(|r| r.part.id.as_str()).collect();
    json!([b.words(), weakest, b.parts.iter().map(|r| double(r.weighted)).collect::<Vec<_>>()])
}

fn admit(input: &Value) -> Value {
    let (parts, ratings) = (parts_of(input), ratings(input));
    let (targets, queued) = (words(input, "targets"), pairs(input, "queued", word));
    let within = Bounds { parts: &parts, targets: &targets, queued: &queued, ratings: &ratings };
    let a = plan_admit::admit(&objects(&words(input, "calls")), &within);
    let item = |i: &Item| json!([i.kind, i.part, i.target, i.why]);
    let planned = plan_admit::planned(&a);
    json!([
        a.admitted.iter().map(item).collect::<Vec<_>>(),
        a.refused.iter().map(|(i, why)| json!([item(i), why])).collect::<Vec<_>>(),
        a.estimates.iter().map(|e| json!([e.part, double(e.value), e.why])).collect::<Vec<_>>(),
        a.estimates_refused,
        planned.iter().map(|p| json!([p.part, p.unit_kind, p.target])).collect::<Vec<_>>(),
    ])
}

fn spec(s: &ToolSpec) -> Value {
    json!([s.name, s.description, held(&schema_text(&s.schema)), "META", s.destructive, s.phase])
}

fn teach(input: &Value) -> Value {
    let position = |p: &Value| Position {
        id: word(&p[0]),
        source: word(&p[1]),
        seed: whole(&p[2]),
        prompt: word(&p[3]),
        choices: crate::guide::words(&p[4]),
        right: p[5].as_array().expect("a list").iter().map(|n| usize::try_from(whole(n)).expect("a size")).collect(),
    };
    let ps: Vec<Position> = list(input, "positions").iter().map(position).collect();
    let (right, asked) = teach_back::grade(&ps, &objects(&words(input, "answers")));
    let read = teach_back::reading("lines", right, asked, "s1", 5);
    json!([
        teach_back::refusal(&ps, &|t| t.contains("held-out")),
        held(&teach_back::brief(&[" One. ".to_string(), "Two".to_string()], &ps)),
        right,
        asked,
        plain(&read),
        teach_back::passed(&read, teach_back::PASS),
        teach_back::passed(&read, 0.2),
    ])
}

fn rate_words() -> Value {
    let of = |xs: &[&str]| {
        let mut xs: Vec<String> = xs.iter().map(ToString::to_string).collect();
        xs.sort();
        xs
    };
    let mut out = vec![plan_admit::SYSTEM.to_string(), teach_back::SYSTEM.to_string()];
    // In the order `Allocation.WRITING` names the kinds.
    let kinds = [
        parts::PLAN,
        parts::LINES,
        parts::DECISIONS,
        parts::FIELD,
        parts::MATCHUP,
        parts::SIDING,
        parts::RULINGS,
        parts::GUIDE,
    ];
    assert_eq!(kinds, parts::KINDS, "every kind");
    out.extend(kinds.iter().map(|k| {
        let (writes, measures) = (allocation::writing(k), allocation::measuring(k));
        format!("{k} [{}] {}", writes.expect("a writer"), measures.expect("a measure"))
    }));
    out.extend(of(plan_admit::PROPOSABLE));
    out.extend(of(plan_admit::NEVER));
    out.extend(of(teach_back::SOURCES));
    json!(out)
}

fn swarm_rate_values() -> Value {
    json!([
        plan_admit::MOST,
        allocation::LAST,
        double(allocation::FLOOR),
        double(allocation::UNTRIED),
        double(allocation::DIMINISH),
        double(allocation::PLANNER_BOOST),
        double(allocation::PLANNER_SHARE),
        double(allocation::STARVE_SHARE),
        allocation::STALE_CYCLES,
        allocation::FEWEST,
        allocation::PLANNED,
        [
            competency::COVERAGE,
            competency::CHECKED,
            competency::SERIES,
            competency::GAMES,
            competency::MISPLAYS,
            competency::STRESS,
            competency::HELD_UP,
            competency::TEACH_BACK
        ],
        [competency::MEASURED, competency::ESTIMATE],
        double(competency::ESTIMATE_HALF),
        double(competency::ESTIMATE_CAP),
    ])
}

/// `swarm-rate`: the parts, their ratings and where the lanes go.
pub fn swarm_rate(input: &Value) -> Value {
    match text(input, "op") {
        "derive" => parts::derive(&inputs(field(input, "of"))).iter().map(part).collect(),
        "changes" => {
            let of = |key: &str| parts::derive(&inputs(field(input, key)));
            json!(parts::changes(&of("before"), &of("after")))
        }
        "rating" => {
            let readings: Vec<Reading> = each(input, "readings");
            let prev: Option<Rating> = maybe(input, "prev").map(from_text);
            let guess = field(input, "guess").as_array().map(|g| (number(&g[0]), word(&g[1])));
            let guess = guess.as_ref().map(|(x, why)| (*x, why.as_str()));
            let next = competency::next(prev.as_ref(), "lines", &readings, 60, guess);
            json!([plain(&competency::combine("lines", &readings, 60, guess)), plain(&next)])
        }
        "fresh" => {
            let web = vec![WebDeck { id: "w".to_string(), name: "Deck".to_string(), share: 0.25, mine: false }];
            let ps = parts::derive(&parts::Inputs { web, ..parts::Inputs::new("d1") });
            let runnable = [
                "teach-back",
                "check",
                "series",
                "chapter",
                "study-line",
                "study-decision",
                "opponent-read",
                "matchup-study",
            ];
            let start = |known: HashMap<String, Rating>| {
                Inputs::new(ps.clone(), known, Vec::new(), runnable.map(str::to_string).to_vec())
            };
            let whole = |p: &Part| {
                let r = competency::combine(&p.id, &[], 0, None);
                let r = Rating { low: 1.0, point: 1.0, high: 1.0, kind: competency::MEASURED.to_string(), ..r };
                (p.id.clone(), r)
            };
            let known = ps.iter().map(whole).collect();
            json!([
                ps.iter().map(part).collect::<Vec<_>>(),
                choices(&allocation::choose(&start(HashMap::new()), 3)),
                choices(&allocation::choose(&start(known), 3)),
            ])
        }
        "ready" => {
            let r = Rating { kind: text(input, "kind").to_string(), ..competency::combine("p", &[], 0, None) };
            let has: Vec<bool> = list(input, "has").iter().map(|b| *b == json!(true)).collect();
            let x = competency::readiness(&r, has[0], has[1], has[2]);
            json!([x.covered, x.grounded, x.followable, x.ready(), x.missing()])
        }
        "yield" => {
            let results: Vec<UnitResult> = each(input, "results");
            double(allocation::yield_of(&results, text(input, "part"), text(input, "unit")))
        }
        "choose" => allocate(input),
        "board" => board(input),
        "rests" => resting(input),
        "repeats" => {
            let entry = |key: &str| {
                neue_core::ai::playbook::playbook::read(Some(text(input, key)), "d1")
                    .expect("a playbook")
                    .entries
                    .remove(0)
            };
            json!(rests::repeats(&entry("a"), &entry("b")))
        }
        "admit" => admit(input),
        "spec" => match text(input, "name") {
            plan_admit::TOOL => spec(&plan_admit::SPEC),
            teach_back::TOOL => spec(&teach_back::SPEC),
            _ => spec(&keeper_verdict::SPEC),
        },
        "words" => rate_words(),
        "teach" => teach(input),
        "sat" => {
            let size = |key: &str| usize::try_from(int(input, key)).expect("a size");
            let r = teach_back::reading("p", size("right"), size("asked"), "s", 1);
            let passed = [teach_back::PASS, 0.0, r.low].map(|bar| teach_back::passed(&r, bar));
            json!([double(r.low), double(r.high), passed[0], passed[1], passed[2]])
        }
        "seed" => {
            let used: Vec<i64> = list(input, "used").iter().map(whole).collect();
            json!(teach_back::seed(text(input, "part"), long(input, "sitting"), &used))
        }
        "values" => swarm_rate_values(),
        op => unasked(op),
    }
}

// ---- swarm-measure ---------------------------------------------------------------------------------------------------

fn gate(x: &Result<GateEntry, &'static str>) -> Value {
    match x {
        Ok(e) => json!(gate_ledger::line(e).expect("a line")),
        Err(why) => json!(format!("no: {why}")),
    }
}

fn ledger(t: &str) -> Value {
    let all = gate_ledger::read(Some(t));
    let lines: Vec<String> = all.iter().map(|e| gate_ledger::line(e).expect("a line")).collect();
    let called = ["w", "v", "2026-W49"].map(|w| gate_ledger::called(&all, w));
    let refused = ["k", "k1", "k3", "j", "new"]
        .iter()
        .flat_map(|k| ["w", "v"].map(|w| gate_ledger::refusal(&all, k, w)))
        .collect::<Vec<_>>();
    let long = "w".repeat(601);
    let passed = Found { pass: true, p: Some(0.5), words: &long };
    let failed = Found { pass: false, p: None, words: "Its words." };
    let mut verdicts: Vec<Value> =
        ["k", "k1", "k2", "new"].iter().map(|k| gate(&gate_ledger::verdict(&all, k, 5, &passed))).collect();
    verdicts.extend(
        [("p", "b"), ("p", ""), ("x", "b")]
            .iter()
            .map(|(print, book)| gate(&gate_ledger::verdict_of(&all, "k", 5, &failed, print, book))),
    );
    json!({
        "lines": lines,
        "next": gate_ledger::next(&all),
        "called": called,
        "regressed": gate_ledger::regressed(&all),
        "refused": refused,
        "verdicts": verdicts,
    })
}

fn declare(input: &Value) -> Value {
    let q = Question {
        question: "Is it?".to_string(),
        arm_a: "a".to_string(),
        arm_b: "b".to_string(),
        print: "p".to_string(),
        seeds: list(input, "seeds").iter().map(whole).collect(),
        deals: int(input, "deals"),
        stop: "all of them".to_string(),
        week: "w".to_string(),
        book: text(input, "book").to_string(),
    };
    let d = gate_ledger::declare(&gate_ledger::read(maybe(input, "text")), 9, &q);
    let runs = d.as_ref().ok().map(|e| {
        let sets: [&[i64]; 4] = [&[3, 4], &[4, 3], &[3], &[]];
        sets.map(|s| gate_ledger::run_refusal(e, s))
    });
    json!([gate(&d), runs])
}

fn three(input: &Value) -> Value {
    let drafts = drafts(input);
    let l = three_way::labelled(&drafts, long(input, "seed"));
    let picks = [
        None,
        Some("{}"),
        Some(r#"{"pick":" a "}"#),
        Some(r#"{"pick":"none"}"#),
        Some(r#"{"pick":"B"}"#),
        Some(r#"{"pick":"D"}"#),
        Some(r#"{"pick":""}"#),
    ]
    .map(|p| three_way::pick(p.map(object_of).as_ref(), &l));
    let labels: Vec<Value> = l.iter().map(|(n, d)| json!([n, d.id])).collect();
    json!([labels, held(&three_way::brief(&l, "Study it.")), picks])
}

fn sitting(at: i64, flags: &str) -> Sitting {
    Sitting { at, right: flags.chars().map(|c| c == '1').collect() }
}

fn swarm_measure_values() -> Value {
    json!([
        gate_ledger::WEEKLY,
        double(gate_ledger::ALPHA),
        [gate_ledger::DECLARED, gate_ledger::VERDICT],
        double(three_way::SHARE),
        three_way::LABELS,
    ])
}

/// `swarm-measure`: gates, three writers and the sealed exam.
pub fn swarm_measure(input: &Value) -> Value {
    match text(input, "op") {
        "ledger" => ledger(text(input, "text")),
        "key" => {
            let p = words(input, "parts");
            json!(gate_ledger::key(&p[0], &p[1], &p[2], &p[3]))
        }
        "declare" => declare(input),
        "wanted" => {
            let share = field(input, "share");
            let share = (!share.is_null()).then(|| number(share));
            json!(three_way::wanted(maybe(input, "mark"), share, flag(input, "held"), flag(input, "on")))
        }
        "three" => three(input),
        "apart" => json!(three_way::apart(&drafts(input).iter().collect::<Vec<_>>())),
        "due" => {
            json!(sealed_exam::due(field(input, "last").as_i64(), sealed_exam::WEEK_MS, flag(input, "on")))
        }
        "sit" => json!(sealed_exam::refusal(maybe(input, "provider"), int(input, "writers"))),
        "mcnemar" => {
            let (x, y) = (sitting(1, text(input, "before")), sitting(2, text(input, "now")));
            json!([double(sealed_exam::mcnemar(&x, &y)), double(x.score()), double(y.score())])
        }
        "falls" => {
            let one = |s: &Value| Sitting {
                at: whole(&s[0]),
                right: s[1].as_array().expect("a list").iter().map(|b| *b == json!(true)).collect(),
            };
            json!(sealed_exam::two_falls(&list(input, "sat").iter().map(one).collect::<Vec<_>>()))
        }
        "off" => json!([three_way::ENABLED, sealed_exam::ENABLED, sealed_exam::WEEK_MS]),
        "values" => swarm_measure_values(),
        op => unasked(op),
    }
}
