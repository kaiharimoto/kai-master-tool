//! R6.5b's lanes of what a Heavy Swarm unit writes, in the shapes `ParitySwarmKeep.kt` wrote Kotlin's answers: `swarm-keep` and
//! `swarm-journal`.

use neue_core::ai::brain::brain_items::BrainState;
use neue_core::ai::brain::sleep::sleep::BrainView;
use neue_core::ai::crew::crew_review::EntryChange;
use neue_core::ai::evidence::evidence::Source;
use neue_core::ai::playbook::matchup_words;
use neue_core::ai::playbook::playbook::{self, Play, Playbook};
use neue_core::ai::report::book::guide_book::{self, Chapter, GuideBook};
use neue_core::ai::seminar::seminar::Seminar;
use neue_core::ai::siding_judge;
use neue_core::ai::swarm::campaign::Campaign;
use neue_core::ai::swarm::campaign_log;
use neue_core::ai::swarm::failover;
use neue_core::ai::swarm::keep::draft::{self, Draft, DraftKind, Held, Who};
use neue_core::ai::swarm::keep::keep_gates::{self, Brain, Context, Refusal};
use neue_core::ai::swarm::keep::keep_journal::{self, JournalEntry, JournalOutcome, Reversal};
use neue_core::ai::swarm::keep::keeper_brief::{self, Shown};
use neue_core::ai::swarm::keep::keeper_calibration::{self, Cls, Review};
use neue_core::ai::swarm::keep::keeper_verdict::{self, Facts, Verdict};
use neue_core::ai::swarm::keep::{conflicts, injection_signs, keep_apply, keeper_pick, seminar_cite, unit_job};
use neue_core::ai::swarm::progress_chapter;
use neue_core::ai::swarm::rate::competency::Readiness;
use neue_core::ai::swarm::regional_view::{self, Matchup, Sourced};
use neue_core::ai::swarm::swarm_book::{self, Step};
use neue_core::ai::swarm::swarm_feed;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_core::siding::deck_siding::Turn;
use serde_json::{Value, json};

use crate::course::{flag, int, list, long, maybe, text, word, words};
use crate::learn_sleep;
use crate::petting::blank_card;
use crate::swarm::{day, each, from_text, held, number, objects, pairs, part_of, plain, ratings, unasked};
use neue_parity::double_bits as double;

// ---- swarm-keep ------------------------------------------------------------------------------------------------------

fn draft_of(input: &Value) -> Draft {
    draft::read(maybe(input, "draft")).expect("a draft")
}

fn book_text(b: &Playbook) -> String {
    plain(b)
}

fn state(name: &str) -> BrainState {
    *BrainState::ENTRIES.iter().find(|s| s.word() == name).unwrap_or_else(|| panic!("no state {name}"))
}

fn judge(input: &Value) -> Value {
    let (d, stored): (Draft, Playbook) = (draft_of(input), from_text(text(input, "stored")));
    let sources: Vec<Source> =
        list(input, "sources").iter().map(|s| Source::new(&word(&s[0]), &word(&s[1]), &word(&s[2]))).collect();
    let (held, scope) = (words(input, "held"), words(input, "scope"));
    let states = pairs(input, "states", |s| state(&word(s)));
    let seminars: Vec<Seminar> = each(input, "seminars");
    let mut view = BrainView::new(playbook::Playbook::new("d1"));
    view.guide = words(input, "guide");
    let marks = maybe(input, "marks");
    if let Some(marks) = marks {
        view.marks = from_text(marks);
    }
    let c = Context {
        stored: &stored,
        sources: &sources,
        held_out: &|r| held.iter().any(|h| r.contains(h.as_str())),
        scope: &scope,
        states: &states,
        now: 60,
        seminars: &|id| seminars.iter().find(|s| s.id == id),
        brain: marks.map(|_| Brain { view: &view, read: &learn_sleep::read }),
        matchups: None,
        rules: None,
    };
    let refused: Vec<String> = keep_gates::judge(&d, &c).iter().map(ToString::to_string).collect();
    let may: Vec<&str> = conflicts::candidates(&d, &stored).iter().map(|p| p.id.as_str()).collect();
    let passing: Vec<Vec<String>> =
        d.ops.iter().map(|op| d.passing(op).iter().map(|r| r.reference()).collect()).collect();
    let corrections = stored.entries.iter().filter(|p| conflicts::is_correction(p)).count();
    json!([refused, may, conflicts::omitted(&d, &stored), keep_journal::title(&d), corrections, passing])
}

fn changes(xs: &[EntryChange]) -> Vec<String> {
    xs.iter().map(plain).collect()
}

fn apply(input: &Value) -> Value {
    let stored: Playbook = from_text(text(input, "stored"));
    match keep_apply::apply(&stored, &draft_of(input), long(input, "now")) {
        Ok(a) => json!([book_text(&a.book), a.ids, changes(&a.undo), a.items()]),
        Err(why) => json!(["no", why]),
    }
}

fn undo(input: &Value) -> Value {
    let now: Playbook = from_text(text(input, "now"));
    let undo: Vec<EntryChange> = each(input, "undo");
    let back = match keep_apply::undo(&now, &undo) {
        Ok(b) => json!(book_text(&b)),
        Err(why) => json!(["no", why]),
    };
    json!([
        back,
        keep_apply::landed(&now, &undo),
        keep_apply::still_in(&now, &undo),
        keep_apply::left_in(&now, &undo),
        keep_apply::stands(&now, &undo),
        changes(&keep_apply::checked_since(Some(&now), &undo))
    ])
}

fn verdict(input: &Value) -> Value {
    let facts = Facts {
        draft: "u1".to_string(),
        refs: vec!["run-1".to_string(), "proof-1".to_string()],
        candidates: words(input, "candidates"),
        settled: flag(input, "settled"),
    };
    let v = keeper_verdict::read(&objects(&words(input, "calls")), &facts, &Who::new("a", "", ""));
    let answers = &v.contradicts.0;
    json!([v.outcome.word(), v.sure, v.reasons, v.relied, answers, v.void, v.keeper.connection, v.pick])
}

fn pick(input: &Value) -> Value {
    let who = |c: &Value| Who::new(&word(&c[0]), &word(&c[1]), &word(&c[2]));
    let candidates: Vec<Who> = list(input, "candidates").iter().map(who).collect();
    match keeper_pick::choose(&draft_of(input), &candidates) {
        Ok(p) => {
            json!([p.keepers.iter().map(|k| k.connection.as_str()).collect::<Vec<_>>(), p.same_model])
        }
        Err(why) => json!(["no", why]),
    }
}

fn brief(input: &Value) -> Value {
    let (d, stored): (Draft, Playbook) = (draft_of(input), from_text(text(input, "stored")));
    let related: Playbook = from_text(text(input, "related"));
    let (text, facts) = keeper_brief::of(
        &d,
        &Shown {
            unit_brief: text(input, "job"),
            candidates: &conflicts::candidates(&d, &stored),
            related: &related.entries.iter().collect::<Vec<_>>(),
            cards: &pairs(input, "cards", word),
            precedents: &words(input, "precedents"),
            proofs: &pairs(input, "proofs", word),
            omitted: conflicts::omitted(&d, &stored),
            deck: &words(input, "deck"),
        },
    );
    json!([text, facts.draft, facts.refs, facts.candidates, facts.settled])
}

/// The deck and the cards the exporter's siding is judged on.
fn sided_cards() -> (Deck, CardIndex) {
    let made = |(id, name, fused, alternate): (i32, &str, bool, Option<i32>)| Card {
        type_name: if fused { "Fusion Monster" } else { "Effect Monster" }.to_string(),
        frame_type: if fused { "fusion" } else { "effect" }.to_string(),
        alternate_ids: alternate.into_iter().map(CardId).collect(),
        id: CardId(id),
        name: name.to_string(),
        ..blank_card()
    };
    let cards = [
        (1, "Paper Lantern", false, Some(11)),
        (2, "Ember Fox", false, None),
        (3, "Tide Bell", false, None),
        (4, "Marsh Warden, the Second", false, None),
        (5, "Reed Wyrm", true, None),
        (6, "Elsewhere Heron", false, None),
    ];
    let copies =
        |of: &[(i32, usize)]| of.iter().flat_map(|(id, n)| std::iter::repeat_n(CardId(*id), *n)).collect::<Vec<_>>();
    let deck = Deck {
        main: copies(&[(11, 2), (1, 1), (2, 37)]),
        extra: copies(&[(5, 1), (99, 1)]),
        side: copies(&[(3, 3), (4, 2), (5, 1)]),
    };
    (deck, CardIndex::build(cards.map(made).to_vec()))
}

/// Asks `does` with what a matchup is held to on that deck.
fn held_to<T>(does: impl FnOnce(&matchup_words::Held<'_>) -> T) -> T {
    let (deck, index) = sided_cards();
    let sided =
        |out: &[String], into: &[String]| siding_judge::judge(&deck, out, into, &index).err().unwrap_or_default();
    let names =
        ["Paper Lantern", "Ember Fox", "Tide Bell", "Marsh Warden, the Second", "Reed"].map(ToString::to_string);
    let is_card = |name: &str| index.by_name(name).is_some();
    let of = |ids: &[CardId]| ids.iter().filter_map(|id| index.by_id(*id)).map(|c| c.name.clone()).collect::<Vec<_>>();
    let (main, side) = (of(&deck.main), of(&deck.side));
    does(&matchup_words::Held { sided: &sided, names: &names, main: &main, side: &side, is_card: Some(&is_card) })
}

fn sided(input: &Value) -> Value {
    let (deck, index) = sided_cards();
    let got = siding_judge::judge(&deck, &words(input, "out"), &words(input, "in"), &index);
    let ids = |cards: &[CardId]| cards.iter().map(|c| c.0).collect::<Vec<_>>();
    let plan = got.as_ref().ok();
    let problems = got.as_ref().err().cloned().unwrap_or_default();
    json!([plan.map(|p| ids(&p.out)), plan.map(|p| ids(&p.into)), problems, siding_judge::refusal(&problems)])
}

/// The refusals of a draft of the exporter's deck, held to its siding.
fn matchups_judged(d: &Draft, stored: &Playbook) -> Vec<Refusal> {
    let scope = ["playbook:d1".to_string()];
    held_to(|held| {
        let c = Context {
            stored,
            sources: &[],
            held_out: &|_| false,
            scope: &scope,
            states: &[],
            now: 60,
            seminars: &|_| None,
            brain: None,
            matchups: Some(*held),
            rules: None,
        };
        keep_gates::judge(d, &c)
    })
}

fn matchup(input: &Value) -> Value {
    let p: Play = from_text(text(input, "play"));
    let was: Option<Play> = maybe(input, "was").map(from_text);
    let (d, stored): (Draft, Playbook) = (draft_of(input), from_text(text(input, "stored")));
    let plans = matchup_words::plans(&p.body);
    let turn = |t: Turn| if t == Turn::First { "FIRST" } else { "SECOND" };
    let plans: Vec<Value> = plans.iter().map(|w| json!([w.turn.map(turn), w.out, w.into])).collect();
    let general: Vec<bool> = p.sources.iter().map(|s| matchup_words::general(&s.ref_)).collect();
    let gates: Vec<String> = matchups_judged(&d, &stored).iter().map(ToString::to_string).collect();
    held_to(|held| {
        json!([
            matchup_words::unnamed(&p, held),
            matchup_words::missided(&p, held),
            matchup_words::unsourced(&p),
            matchup_words::tells_to_side(&p.body, held.names),
            plans,
            general,
            gates,
            matchup_words::changed(was.as_ref(), &p)
        ])
    })
}

fn apart(input: &Value) -> Value {
    let (d, stored): (Draft, Playbook) = (draft_of(input), from_text(text(input, "stored")));
    let refusals = matchups_judged(&d, &stored);
    let parts = keep_gates::apart(&d, &refusals);
    let parts = parts.map(|(a, b)| [a, b].map(|d| draft::write(&d).expect("written")));
    json!([refusals.iter().map(|r| r.op.clone()).collect::<Vec<_>>(), parts])
}

fn made(input: &Value) -> Value {
    let (d, was): (Draft, Playbook) = (draft_of(input), from_text(text(input, "was")));
    let ops = d.ops.iter().zip(words(input, "plays")).map(|(op, after)| {
        let after: Play = from_text(&after);
        let made = match was.entry(&op.id).filter(|_| op.op == draft::EDIT) {
            Some(was) => draft::edit(was, &after),
            None => draft::add(&after),
        };
        plain(&made.expect("an op"))
    });
    json!(ops.collect::<Vec<_>>())
}

fn cite(input: &Value) -> Value {
    let cite = seminar_cite::parse(text(input, "ref"), text(input, "quote"));
    if text(input, "quote") == "x" {
        return json!([cite.map(|c| c.seminar), null, null]);
    }
    let s: Option<Seminar> = maybe(input, "seminar").map(from_text);
    let why = |least| cite.as_ref().map(|c| seminar_cite::refusal(c, s.as_ref(), least));
    let read = cite.as_ref().map(|c| json!([c.seminar, c.at, c.quote]));
    json!([read, why(seminar_cite::MIN_WORDS), why(1)])
}

fn keep_words() -> Value {
    let line: Play = from_text(
        r#"{"id":"line-9","kind":"LINE","title":"Lantern into Fox","body":"Normal Summon Paper Lantern, search Ember Fox, then play it.","cards":["Paper Lantern","Ember Fox"],"needs":["Paper Lantern"],"steps":[{"card":"Paper Lantern","action":"Normal Summon","result":"Paper Lantern on the field"},{"card":"Paper Lantern","action":"search Ember Fox","result":"Ember Fox in hand"}],"endBoard":"Paper Lantern, Ember Fox set","sources":[{"ref":"course 1 p. 3"}]}"#,
    );
    let mut out = vec![keeper_brief::SYSTEM.to_string(), keep_gates::text(&line), keep_gates::shape_text(&line)];
    out.extend(DraftKind::ENTRIES.iter().map(|k| {
        let of = DraftKind::of(&format!(" {} ", k.word().to_uppercase())).expect("a kind");
        format!("{} {} {}", k.word(), k.checked(), of.word().to_uppercase())
    }));
    out.push(DraftKind::of("odd").map_or("null", DraftKind::word).to_string());
    out.extend([draft::READ.to_string(), draft::DECK.to_string()]);
    json!(out)
}

fn swarm_keep_values() -> Value {
    json!([
        double(conflicts::ALIKE),
        conflicts::CORRECTION,
        conflicts::MOST,
        [draft::ADD, draft::EDIT],
        [draft::ENGINE, draft::CLAIM, draft::SITTING, draft::READ, draft::DECK, draft::REVIEW],
        draft::RETRY_MS,
        [draft::OPEN, draft::WAITING, draft::AWAITING_KEEPER, draft::KEPT, draft::UNDONE, draft::HELD, draft::REFUSED],
        draft::SETTLED,
        [
            keep_gates::G1,
            keep_gates::G2,
            keep_gates::G3,
            keep_gates::G4,
            keep_gates::G5,
            keep_gates::G6,
            keep_gates::G7,
            keep_gates::G8,
            keep_gates::G9,
            keep_gates::G10,
            keep_gates::G11,
            keep_gates::G12,
            keep_gates::G13
        ],
        [keeper_brief::MOST_CARDS, keeper_brief::MOST_RELATED, keeper_brief::MOST_PRECEDENTS],
        [keeper_verdict::TOOL, keeper_verdict::UNREAD],
        [keeper_verdict::MOST_REASONS, keeper_verdict::REASON_CHARS],
        [seminar_cite::PREFIX, seminar_cite::SEMINAR_READ],
    ])
}

/// `swarm-keep`: a draft, the gates, its judge and the Keep.
pub fn swarm_keep(input: &Value) -> Value {
    match text(input, "op") {
        "draft" => {
            let d = draft::read(maybe(input, "text"));
            json!([
                d.as_ref().map(|d| draft::write(d).expect("written")),
                d.as_ref().map(|d| d.all_writers().iter().map(plain).collect::<Vec<_>>()),
                d.as_ref().map(Draft::outside_sourced),
            ])
        }
        "made" => made(input),
        "judge" => judge(input),
        "apply" => apply(input),
        "undo" => undo(input),
        "signs" => json!(injection_signs::find(text(input, "text"), &words(input, "declared"))),
        "verdict" => verdict(input),
        "combine" => {
            let (outcome, why) = keeper_verdict::combine(&each::<Verdict>(input, "verdicts"), input["outside"] == true);
            json!([outcome.word(), why])
        }
        "pick" => pick(input),
        "maker" => {
            let m = text(input, "model");
            json!([keeper_pick::maker(text(input, "provider"), m), keeper_pick::family(m)])
        }
        "brief" => brief(input),
        "host" => json!(keeper_brief::host(text(input, "source"))),
        "words" => keep_words(),
        "sided" => sided(input),
        "matchup" => matchup(input),
        "apart" => apart(input),
        "job" => json!(unit_job::words(text(input, "kind"), text(input, "against"))),
        "holds" => json!(unit_job::holds(&draft_of(input))),
        "list" => {
            let (deck, index) = sided_cards();
            json!(unit_job::list(&deck, &|id| index.by_id(id).map(|c| c.name.clone())))
        }
        "cite" => cite(input),
        "stale" => {
            let book: Playbook = from_text(text(input, "book"));
            json!(seminar_cite::stale(&book.entries, &from_text(text(input, "seminar"))))
        }
        "wait" => {
            let h: Vec<bool> = list(input, "held").iter().map(|b| *b == json!(true)).collect();
            let held = Held { engine: h[0], claim: h[1], sitting: h[2] };
            json!(draft::wait_ready(text(input, "for"), 0, long(input, "since"), held))
        }
        "jaccard" => double(conflicts::jaccard(&words(input, "a"), &words(input, "b"))),
        "values" => swarm_keep_values(),
        op => unasked(op),
    }
}

// ---- swarm-journal ---------------------------------------------------------------------------------------------------

fn chapter(c: Chapter) -> String {
    let mut book = GuideBook::new("Made up");
    book.chapters.push(c);
    guide_book::write(&book).expect("written")
}

fn reviewed(xs: &[(&JournalEntry, Review)]) -> Vec<String> {
    xs.iter().map(|(e, v)| format!("{} {} {}", e.n, v.agreed, v.sampled)).collect()
}

fn once<T: PartialEq>(xs: impl Iterator<Item = T>) -> Vec<T> {
    let mut out = Vec::new();
    for x in xs {
        if !out.contains(&x) {
            out.push(x);
        }
    }
    out
}

fn numbers<'a>(xs: impl IntoIterator<Item = &'a JournalEntry>) -> Vec<i32> {
    xs.into_iter().map(|e| e.n).collect()
}

#[allow(clippy::too_many_lines)]
fn journaled(all: &[JournalEntry], log: &str, whole: bool) -> Value {
    let resumed = [("own-play".to_string(), 4), ("field+outside".to_string(), 9)];
    let first = keeper_calibration::read(all, 0.85, &[]);
    let second = keeper_calibration::read(all, 0.5, &resumed);
    let standing = keep_journal::standing(all);
    let row = |e: &JournalEntry| {
        let stands = standing.iter().find(|s| s.draft == e.draft).copied();
        swarm_feed::row(e, &keeper_calibration::of(e).id(), e.n % 2 == 0, stands)
    };
    let rows: Vec<_> = all.iter().map(row).collect();
    let v = campaign_log::fold(&campaign_log::read(Some(log)), &day);
    let campaign = Campaign { name: if whole { " " } else { "Study" }.to_string(), ..Campaign::new("c1", "d1") };
    let progress = progress_chapter::build(&progress_chapter::Input {
        campaign: &campaign,
        view: &v,
        journal: all,
        since: i32::try_from(all.len() / 3).expect("few"),
        calibration: &first,
        spend: &failover::warn_read(&v, "day 0", 150.0),
        providers: &if whole { vec!["m on a: answering".to_string()] } else { Vec::new() },
        sleep_suggestion: if whole { "A sleep would help." } else { " " },
        log: &campaign_log::read(Some(log)),
        written: if whole { "26 Dec 2026, 07:14" } else { " " },
    });
    let sourced = progress_chapter::every_number_has_a_source(&progress);
    let drafts = once(all.iter().map(|e| e.draft.as_str())).into_iter().map(|d| {
        let undo: Vec<&str> = keep_journal::last_undo(all, d).iter().map(|c| c.id.as_str()).collect();
        let waits = |why| keep_journal::said_waiting(all, d, why);
        json!([keep_journal::keeping(all, d).map(|e| e.n), undo, waits("out"), waits(keep_journal::KEEPING)])
    });
    let readings = first.iter().chain(&second).map(|r| {
        json!([r.cls.id(), r.agreed, r.sampled, double(r.low), double(r.high), r.reversed_of_ten, r.paused, r.words()])
    });
    let samples = [("c1", "2026-12-03"), ("c1", "2026-12-04"), ("c2", "")].iter().flat_map(|(c, d)| {
        let sample = |k, looked: &[i32]| numbers(keeper_calibration::sample(all, c, d, k, looked));
        [sample(5, &[]), sample(2, &[1, 2, 5])]
    });
    let contradicted = ["p:line-1".to_string(), "p:line-3".to_string()];
    let classes = keeper_calibration::ALL.iter().map(|cls| {
        let (ok, n) = keeper_calibration::held_up(all, *cls, &contradicted);
        let at = keeper_calibration::held_up_at(all, *cls);
        json!([keeper_calibration::precedents(all, *cls), ok, n, at])
    });
    let progress = chapter(progress);
    let lines: String = all.iter().map(|e| keep_journal::line(e).expect("a line")).collect();
    let counts: Vec<Value> = keep_journal::counts(all).iter().map(|(o, n)| json!([o.word(), n])).collect();
    json!({
        "lines": held(&lines),
        "next": keep_journal::next(all),
        "standing": numbers(standing.iter().copied()),
        "decisions": numbers(keep_journal::decisions(all)),
        "counts": counts,
        "drafts": drafts.collect::<Vec<_>>(),
        "built": once(all.iter().map(|e| e.n)).iter().map(|n| keep_journal::built_on(all, *n)).collect::<Vec<_>>(),
        "reviews": reviewed(&keeper_calibration::reviews(all)),
        "advisor": reviewed(&keeper_calibration::advisor_reviews(all)),
        "mine": numbers(all.iter().filter(|e| keeper_calibration::by_advisor(e))),
        "readings": readings.collect::<Vec<_>>(),
        "samples": samples.collect::<Vec<_>>(),
        "classes": classes.collect::<Vec<_>>(),
        "by": once(all.iter().map(|e| e.by.words())),
        "rows": held(&swarm_feed::encode_page(&rows).expect("written")),
        "batch": swarm_feed::batch_print(&rows),
        "progress": if whole { progress } else { held(&progress) },
        "sourced": sourced,
    })
}

fn sourced(v: &Value) -> Option<Sourced> {
    v.as_array().map(|x| Sourced { value: number(&x[0]), low: number(&x[1]), high: number(&x[2]), source: word(&x[3]) })
}

fn regional(input: &Value) -> Value {
    let numbers = list(input, "numbers");
    let parts: Vec<_> = list(input, "parts").iter().map(part_of).collect();
    let yes = |v: &Value| *v == json!(true);
    let matchup = |m: &Value| Matchup {
        part: parts.iter().find(|p| p.id == word(&m[0])).expect("a part").clone(),
        their_plan: word(&m[1]),
        your_line: word(&m[2]),
        side: word(&m[3]),
        win: sourced(&m[4]),
        chapter: word(&m[5]),
        missing: crate::guide::words(&m[6]),
    };
    let readiness = |r: &Value| {
        let x = Readiness { covered: yes(&r[1]), grounded: yes(&r[2]), followable: yes(&r[3]) };
        (word(&r[0]), x)
    };
    let c = regional_view::build(&regional_view::Input {
        deck_name: "Made up".to_string(),
        from_games: sourced(&numbers[0]),
        from_series: sourced(&numbers[1]),
        exam: sourced(&numbers[2]),
        ratings: ratings(input),
        readiness: list(input, "ready").iter().map(readiness).collect(),
        matchups: list(input, "matchups").iter().map(matchup).collect(),
        doing: pairs(input, "doing", word),
        chapters: pairs(input, "chapters", word),
        parts: parts.clone(),
    });
    let ok = regional_view::every_number_has_its_source(&c);
    json!([chapter(c), ok])
}

fn step(s: &Step) -> Value {
    match s {
        Step::Write(text) => json!(["write", text]),
        Step::Same => json!(["same"]),
        Step::Unreadable(why) => json!(["left", why]),
    }
}

fn place(input: &Value) -> Value {
    let (stored, exists) = (maybe(input, "text"), flag(input, "exists"));
    let first = regional_view::build(&regional_view::Input { deck_name: "Made up".to_string(), ..Default::default() });
    let second: Chapter = from_text(
        r#"{"id":"swarm-progress","title":"Progress","summary":"s","sections":[{"id":"a","title":"A","blocks":[{"type":"text","text":"Words","id":"t"}]}]}"#,
    );
    let put = |t: Option<&str>, there| {
        swarm_book::place(t, "Fresh", there, |b| progress_chapter::into(&b, &second)).expect("placed")
    };
    let one = swarm_book::place(stored, "Fresh", exists, |b| regional_view::into(&b, &first)).expect("placed");
    let two = put(stored, exists);
    let again = match &two {
        Step::Write(t) => Some(step(&put(Some(t), true))),
        _ => None,
    };
    let shared = guide_book::read(stored).map(|b| {
        let s = swarm_book::shared(&b);
        json!([s.chapters.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), s.writing_style])
    });
    json!([step(&one), step(&two), again, shared])
}

fn reverse(input: &Value) -> Value {
    let all = keep_journal::read(maybe(input, "text"));
    let n = int(input, "of");
    let of = all.iter().find(|e| e.n == n).expect("an entry");
    let (device, why) = (text(input, "device"), text(input, "why"));
    let undone = Reversal {
        device,
        why,
        undo: vec![EntryChange { id: "line-1".to_string(), before: None, after: None }],
        items: vec!["p:line-1".to_string()],
        sampled: true,
    };
    let kept = Reversal { device, why, ..Reversal::default() };
    let lines = [
        keep_journal::reversal(&all, of, JournalOutcome::Undone, 50, undone),
        keep_journal::reversal(&all, of, JournalOutcome::Kept, 50, kept),
        keep_journal::agreement(&all, of, device, 50, true),
    ];
    json!(lines.iter().map(|e| keep_journal::line(e).expect("a line")).collect::<Vec<_>>())
}

fn swarm_journal_values() -> Value {
    json!([
        [keep_journal::DESK, keep_journal::OPERATOR],
        [keeper_calibration::OWN_PLAY, keeper_calibration::OWN_WORDS, keeper_calibration::FIELD],
        [
            keeper_calibration::MIN_SAMPLED,
            keeper_calibration::LAST,
            keeper_calibration::REVERSALS,
            keeper_calibration::RESUME_RUN
        ],
        [progress_chapter::ID, progress_chapter::SOURCE, regional_view::ID, regional_view::SOURCE],
        [swarm_book::UNREADABLE, swarm_book::NEWER],
    ])
}

/// `swarm-journal`: every decision, how far the person agrees, and the chapters and rows it is shown in.
pub fn swarm_journal(input: &Value) -> Value {
    match text(input, "op") {
        "journal" => journaled(&keep_journal::read(maybe(input, "text")), text(input, "log"), flag(input, "whole")),
        "reverse" => reverse(input),
        "class" => json!(keeper_calibration::of_id(text(input, "id")).map(Cls::words)),
        "regional" => regional(input),
        "place" => place(input),
        "said" => {
            let mut views = swarm_book::VIEWS.to_vec();
            views.sort_unstable();
            let mut out = vec![swarm_book::VIEW_PREFIX, progress_chapter::RESERVED_FIRST];
            out.extend(views);
            json!(out)
        }
        "sourced" => {
            let book = guide_book::read(maybe(input, "book")).expect("a book");
            let c = &book.chapters[0];
            json!([progress_chapter::every_number_has_a_source(c), regional_view::every_number_has_its_source(c)])
        }
        "shown" => {
            let (many, again) = (int(input, "n"), int(input, "again"));
            let one = |i: i32| {
                let outcome = if i % 3 == 0 { JournalOutcome::Held } else { JournalOutcome::Kept };
                JournalEntry::new(i, 5, "c1", &format!("d{}", i % again), outcome)
            };
            let all: Vec<JournalEntry> = (1..=many).map(one).collect();
            let decided: Vec<&JournalEntry> = all.iter().collect();
            let shown = swarm_feed::shown(&decided, &keep_journal::standing(&all), &[6, 9, many]);
            json!(shown.iter().map(|e| e.n).collect::<Vec<_>>())
        }
        "values" => swarm_journal_values(),
        op => unasked(op),
    }
}
