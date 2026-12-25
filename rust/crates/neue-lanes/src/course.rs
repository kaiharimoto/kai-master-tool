//! R6.4b's course lanes, in the shapes `ParityAiCourse*.kt` wrote Kotlin's answers: `course-guard`, `course-kept`,
//! `course-replays` and `course-study`.

use std::cell::RefCell;

use neue_core::ai::course::browse_guard::{self, PageElement};
use neue_core::ai::course::course::{self, Course};
use neue_core::ai::course::course_brief::{self, CourseSkill};
use neue_core::ai::course::course_export::{self, ChapterDoc, ReplayDoc};
use neue_core::ai::course::course_reading::{self, Doc, Section};
use neue_core::ai::course::db_replay::{self, Action, DbReplay};
use neue_core::ai::course::page_snapshot::{self, PageImage};
use neue_core::ai::course::replay_library::{self, Added, Reading};
use neue_core::ai::course::replay_stats;
use neue_core::ai::course::study_chunks::{self, Part, RetryKind};
use neue_core::ai::course::study_queue::{self, Step};
use neue_core::ai::course::transcript::{self, Line, Transcript};
use neue_core::ai::course::{chapters, course_orphans, human_pace};
use neue_core::kotlinx::{self, Config, Typed};
use neue_core::sync::sha256::hex_text;
use neue_parity::double_bits;
use serde_json::{Value, json};

pub(crate) fn field<'a>(input: &'a Value, key: &str) -> &'a Value {
    input.get(key).unwrap_or_else(|| panic!("the input has no {key:?}: {input}"))
}

pub(crate) fn text<'a>(input: &'a Value, key: &str) -> &'a str {
    field(input, key).as_str().unwrap_or_else(|| panic!("{key:?} is not text: {input}"))
}

pub(crate) fn maybe<'a>(input: &'a Value, key: &str) -> Option<&'a str> {
    field(input, key).as_str()
}

pub(crate) fn flag(input: &Value, key: &str) -> bool {
    field(input, key).as_bool().unwrap_or_else(|| panic!("{key:?} is not true or false: {input}"))
}

pub(crate) fn long(input: &Value, key: &str) -> i64 {
    field(input, key).as_i64().unwrap_or_else(|| panic!("{key:?} is not a whole number: {input}"))
}

pub(crate) fn int(input: &Value, key: &str) -> i32 {
    i32::try_from(long(input, key)).expect("an Int")
}

pub(crate) fn size(input: &Value, key: &str) -> usize {
    usize::try_from(long(input, key)).expect("a size")
}

pub(crate) fn list<'a>(input: &'a Value, key: &str) -> &'a Vec<Value> {
    field(input, key).as_array().unwrap_or_else(|| panic!("{key:?} is not a list: {input}"))
}

pub(crate) fn word(v: &Value) -> String {
    v.as_str().unwrap_or_else(|| panic!("not text: {v}")).to_string()
}

pub(crate) fn words(input: &Value, key: &str) -> Vec<String> {
    list(input, key).iter().map(word).collect()
}

/// A double the fixture holds as its bits.
pub(crate) fn double(input: &Value, key: &str) -> f64 {
    f64::from_bits(u64::from_str_radix(text(field(input, key), "bits"), 16).expect("a double's bits"))
}

/// Lists of two texts.
fn pairs(input: &Value, key: &str) -> Vec<(String, String)> {
    list(input, key).iter().map(|p| (word(&p[0]), word(&p[1]))).collect()
}

/// How an input holds a course or a page: its defaults left out.
const SMALL: Config = Config::DEFAULT;

fn read<T: Typed>(text: &str) -> T {
    kotlinx::decode(text, &SMALL).unwrap_or_else(|why| panic!("{why}: {text}"))
}

fn course_at(input: &Value) -> Course {
    read(text(input, "course"))
}

fn courses_at(input: &Value) -> Vec<Course> {
    words(input, "courses").iter().map(|t| read(t)).collect()
}

fn written(c: &Course) -> Value {
    json!(kotlinx::encode(c, &SMALL).expect("a course is written"))
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len() / 2).map(|i| u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).expect("hex")).collect()
}

/// A long text by its digest and its length.
fn held(t: &str) -> String {
    let length = t.encode_utf16().count();
    if length <= 240 { t.to_string() } else { format!("{} {length}", hex_text(t)) }
}

// ---- course-guard ------------------------------------------------------------------------------------------------

/// `course-guard`: what a course study may open and press, the chapters of a guide, a text a part at a time, how fast.
pub fn course_guard(input: &Value) -> Value {
    match text(input, "op") {
        "hosts" => json!(browse_guard::hosts(&course_at(input))),
        "host" => json!(browse_guard::host(text(input, "url"))),
        "open" => json!(browse_guard::open_refusal(text(input, "url"), &course_at(input))),
        "landed" => {
            json!(browse_guard::landed_refusal(text(input, "url"), &course_at(input), flag(input, "replay")))
        }
        "login" => json!(browse_guard::login_page(text(input, "url"), flag(input, "password"))),
        "inGuide" => json!(browse_guard::in_guide(text(input, "href"), &course_at(input))),
        "absolute" => json!(chapters::absolute(text(input, "href"), text(input, "page"))),
        "click" => {
            json!(browse_guard::click_refusal(
                &read::<PageElement>(text(input, "element")),
                &course_at(input),
                input.get("heard").is_some()
            ))
        }
        "links" => chapters::from_links(&pairs(input, "links"), text(input, "start"))
            .iter()
            .map(|c| json!([c.n, c.title, c.url]))
            .collect(),
        "title" => json!(chapters::title(text(input, "text"))),
        "part" => json!(chapters::part(text(input, "text"), int(input, "from"), int(input, "count"))),
        "words" => json!(chapters::words(text(input, "text"))),
        "wait" => json!(human_pace::wait(long(input, "last"), long(input, "now"), double(input, "roll"))),
        "pace" => {
            let (c, now) = (course_at(input), long(input, "now"));
            let then = human_pace::loaded(&c, now);
            json!({
                "day": then.loads_day, "loads": then.loads, "spent": human_pace::spent(&c, now),
                "then": human_pace::spent(&then, now), "tomorrow": human_pace::until_tomorrow(now),
            })
        }
        "constants" => json!([
            chapters::MIN,
            chapters::TITLE,
            chapters::TITLE_CUT,
            chapters::PART,
            human_pace::MIN_GAP_MS,
            human_pace::JITTER_MS,
            human_pace::DAILY
        ]),
        op => panic!("no op {op:?}"),
    }
}

// ---- course-kept -------------------------------------------------------------------------------------------------

/// `course-kept`: what is kept of a course, every older shape read, and the replays held out.
pub fn course_kept(input: &Value) -> Value {
    match text(input, "op") {
        "course" => json!(course::read(maybe(input, "text")).map(|c| course::write(&c).expect("written"))),
        "snapshot" => {
            json!(page_snapshot::read(maybe(input, "text")).map(|p| page_snapshot::write(&p).expect("written")))
        }
        "index" => {
            json!(replay_library::write_index(&replay_library::read_index(maybe(input, "text"))).expect("written"))
        }
        "paths" => {
            let (id, n) = (text(input, "id"), int(input, "n"));
            json!([
                course::dir(id),
                course::course_path(id),
                course::page_path(id, n),
                course::notes_path(id, n),
                course::snapshot_path(id, n),
                course::pictures_path(id, n),
                course::frames_path(id, n),
                course::replay_raw_path(id, n),
                course::replay_text_path(id, n),
                course::replay_notes_path(id, n),
                replay_library::index(),
                replay_library::raw(id),
                replay_library::text(id)
            ])
        }
        "id" => json!(course::id_for(text(input, "start"), long(input, "now"))),
        "held" => words(input, "urls").iter().map(|u| json!(course_reading::replay_held(u))).collect(),
        "heldFor" => {
            json!(course_reading::held_for(text(input, "url"), &courses_at(input), &words(input, "studied")))
        }
        "found" => written(&course_at(input).found(int(input, "n"), &words(input, "urls"), &words(input, "studied"))),
        "draw" => written(&course_at(input).draw_exam(&words(input, "studied"))),
        "counts" => {
            let c = course_at(input);
            let gave_up: Vec<bool> = c
                .chapters
                .iter()
                .map(course::Chapter::gave_up)
                .chain(c.replays.iter().map(course::ReplayRef::gave_up))
                .collect();
            json!({
                "done": Course::done(&c), "replaysDone": c.replays_done(),
                "studied": c.studied().iter().map(|r| r.n).collect::<Vec<_>>(), "label": c.label(),
                "renoted": written(&c.renoted()), "gaveUp": gave_up,
                "chapter": c.chapter(2).map(|x| x.state.serial_name()), "replay": c.replay(4).map(|r| r.url.clone()),
                "nothing": c.chapter(99).map(|x| x.title.clone()),
            })
        }
        "orphaned" => {
            let all = courses_at(input);
            course_orphans::orphaned(&all, &words(input, "decks")).iter().map(|c| json!(c.id)).collect()
        }
        "refusal" => json!(course_orphans::refusal(
            &course_at(input),
            text(input, "deck"),
            &words(input, "decks"),
            &courses_at(input),
            flag(input, "busy")
        )),
        "repoint" => written(&course_orphans::repoint(
            &course_at(input),
            text(input, "deck"),
            text(input, "name"),
            long(input, "now"),
        )),
        "worth" => {
            let images: Vec<PageImage> = read(text(input, "images"));
            page_snapshot::worth(&images).iter().map(|i| json!(i.n)).collect()
        }
        "extension" => json!(page_snapshot::extension(&unhex(text(input, "bytes")))),
        "media" => json!(page_snapshot::media_type(text(input, "file"))),
        "marker" => json!(page_snapshot::marker(int(input, "n"), text(input, "alt"))),
        "marked" => json!(page_snapshot::marked(text(input, "text"))),
        "constants" => json!([
            course::ROOT,
            course::DEPTH.to_string(),
            replay_library::DIR,
            course_reading::EVERY.to_string(),
            page_snapshot::MIN_SIDE.to_string(),
            page_snapshot::MAX_PICTURES.to_string(),
            page_snapshot::MAX_BYTES.to_string()
        ]),
        op => panic!("no op {op:?}"),
    }
}

// ---- course-replays ----------------------------------------------------------------------------------------------

fn action(a: &Action) -> Value {
    json!({
        "play": a.play, "player": a.player, "words": a.words, "cards": a.cards, "seconds": double_bits(a.seconds),
        "chat": a.chat, "phase": a.phase, "public": a.public, "at": a.at,
    })
}

fn dump(r: &DbReplay) -> Value {
    let games: Vec<Value> = r
        .games
        .iter()
        .map(|g| {
            let turns: Vec<Value> = g
                .turns
                .iter()
                .map(|t| {
                    json!({ "n": t.n, "player": t.player, "actions": t.actions.iter().map(action).collect::<Vec<_>>() })
                })
                .collect();
            json!({ "n": g.n, "first": g.first, "loser": g.loser, "actions": g.actions(), "turns": turns })
        })
        .collect();
    let asked = r.players.iter().map(String::as_str).chain(["Cy"]);
    json!({
        "players": r.players, "format": r.format, "actions": r.actions(), "talk": r.talk(),
        "opponents": asked.map(|p| r.opponent_of(p)).collect::<Vec<_>>(), "games": games,
    })
}

fn reading(r: &Reading) -> Value {
    let games: Vec<Value> = r
        .games
        .iter()
        .map(|g| {
            let turns: Vec<Value> = g
                .turns
                .iter()
                .map(|t| {
                    let lines: Vec<Value> = t
                        .lines
                        .iter()
                        .map(|l| json!({ "who": l.who, "text": l.text, "chat": l.chat, "phase": l.phase }))
                        .collect();
                    json!({ "n": t.n, "player": t.player, "lines": lines })
                })
                .collect();
            json!({ "n": g.n, "first": g.first, "loser": g.loser, "turns": turns })
        })
        .collect();
    let cards: Vec<Value> = r.cards.iter().map(|(p, cs)| json!({ "player": p, "cards": cs })).collect();
    json!({
        "players": r.players, "format": r.format, "cards": cards, "results": replay_library::results(r),
        "games": games,
    })
}

fn entry(e: &replay_library::Entry) -> Value {
    json!({
        "id": e.id, "url": e.url, "players": e.players, "games": e.games, "course": e.course,
        "courseLabel": e.course_label, "n": e.n, "chapter": e.chapter, "state": e.state, "heldOut": e.held_out,
        "addedAt": e.added_at, "note": e.note, "added": e.added(), "label": e.label(),
    })
}

fn added_at(input: &Value) -> Vec<Added> {
    replay_library::read_index(maybe(input, "added"))
}

fn index(added: &[Added]) -> Value {
    json!(replay_library::write_index(added).expect("written"))
}

fn raw_replay(input: &Value) -> DbReplay {
    db_replay::parse(text(input, "raw")).expect("a replay")
}

/// `course-replays`: a replay read into words, kept and counted.
pub fn course_replays(input: &Value) -> Value {
    match text(input, "op") {
        "url" => {
            let u = text(input, "url");
            json!({ "is": db_replay::is_replay(u), "id": db_replay::id(u), "normal": db_replay::normal(u) })
        }
        "found" => json!(db_replay::found(&pairs(input, "links"), text(input, "text"))),
        "parse" => {
            let raw = text(input, "raw");
            json!({ "error": db_replay::error(raw), "replay": db_replay::parse(raw).as_ref().map(dump) })
        }
        "render" => json!(db_replay::render(&raw_replay(input), text(input, "heading"))),
        "reading" => {
            let r = raw_replay(input);
            json!({
                "reading": reading(&replay_library::reading(&r, flag(input, "private"))),
                "cards": replay_library::cards(&r),
            })
        }
        "stats" => {
            let entries: Vec<replay_stats::Entry> = list(input, "entries")
                .iter()
                .map(|e| replay_stats::Entry { n: int(e, "n"), chapter: int(e, "chapter"), replay: raw_replay(e) })
                .collect();
            let s = replay_stats::of(&entries, maybe(input, "who"), size(input, "top"));
            json!({
                "focus": s.focus, "lead": replay_stats::focus(&entries), "replays": s.replays, "games": s.games,
                "lost": [s.all.lost(), s.first.lost(), s.second.lost()], "openers": s.openers, "used": s.used,
                "faced": s.faced, "talk": s.talk, "words": replay_stats::words(&s, &entries),
            })
        }
        "library" => replay_library::entries(&courses_at(input), &added_at(input)).iter().map(entry).collect(),
        "search" => {
            let all = replay_library::entries(&courses_at(input), &added_at(input));
            let cards = |e: &replay_library::Entry| {
                if e.id.ends_with('3') {
                    vec!["Moth \"C\"".to_string(), "Paper Lantern 3".to_string()]
                } else {
                    Vec::new()
                }
            };
            replay_library::search(&all, text(input, "query"), &cards).iter().map(|e| json!(e.id)).collect()
        }
        "add" => {
            let replay = maybe(input, "raw").and_then(db_replay::parse);
            index(&replay_library::add(
                &added_at(input),
                text(input, "url"),
                replay.as_ref(),
                long(input, "now"),
                text(input, "note"),
            ))
        }
        "remove" => index(&replay_library::remove(&added_at(input), text(input, "id"))),
        "constants" => json!([db_replay::HOST, db_replay::DATA]),
        op => panic!("no op {op:?}"),
    }
}

// ---- course-study ------------------------------------------------------------------------------------------------

fn step(s: &Step) -> Value {
    let numbered = |name: &str, n: &i32| json!([name, n.to_string()]);
    match s {
        Step::List => json!(["List"]),
        Step::Read(n) => numbered("Read", n),
        Step::Notes(n) => numbered("Notes", n),
        Step::Scan(n) => numbered("Scan", n),
        Step::Save(n) => numbered("Save", n),
        Step::Watch(n) => numbered("Watch", n),
        Step::Replay(n) => numbered("Replay", n),
        Step::ReplayNotes(n) => numbered("ReplayNotes", n),
        Step::Distil => json!(["Distil"]),
        Step::Consolidate => json!(["Consolidate"]),
        Step::Done => json!(["Done"]),
        Step::Waiting(why) => json!(["Waiting", why]),
    }
}

fn step_at(input: &Value) -> Step {
    let parts = words(input, "step");
    let n = || parts[1].parse().expect("a number");
    match parts[0].as_str() {
        "List" => Step::List,
        "Read" => Step::Read(n()),
        "Notes" => Step::Notes(n()),
        "Scan" => Step::Scan(n()),
        "Save" => Step::Save(n()),
        "Watch" => Step::Watch(n()),
        "Replay" => Step::Replay(n()),
        "ReplayNotes" => Step::ReplayNotes(n()),
        "Distil" => Step::Distil,
        "Consolidate" => Step::Consolidate,
        "Done" => Step::Done,
        "Waiting" => Step::Waiting(parts[1].clone()),
        other => panic!("no step {other:?}"),
    }
}

fn section(s: &Section) -> Value {
    json!({ "n": s.n, "title": s.title, "text": held(&s.text), "words": s.words() })
}

fn section_at(v: &Value) -> Section {
    Section { n: int(v, "n"), title: text(v, "title").to_string(), text: text(v, "text").to_string() }
}

fn part(p: &Part) -> Value {
    json!([p.first, p.last, p.of, p.label()])
}

fn part_at(input: &Value) -> Part {
    let p = list(input, "part");
    let n = |i: usize| i32::try_from(p[i].as_i64().expect("a number")).expect("an Int");
    Part { first: n(0), last: n(1), of: n(2) }
}

fn retry_kind(name: &str) -> RetryKind {
    match name {
        "WAIT" => RetryKind::Wait,
        "RETRY" => RetryKind::Retry,
        "BLOCK" => RetryKind::Block,
        other => panic!("no kind {other:?}"),
    }
}

fn line_at(v: &Value) -> Line {
    Line { at_ms: v[0].as_i64().expect("a time"), text: word(&v[1]) }
}

fn lines(ls: &[Line]) -> Value {
    ls.iter().map(|l| json!([l.at_ms, l.text])).collect()
}

fn reading_ops(input: &Value) -> Value {
    match text(input, "op") {
        "sections" => course_reading::sections(text(input, "text")).iter().map(section).collect(),
        "numbered" => {
            let t = text(input, "text");
            json!({
                "numbered": held(&course_reading::numbered(t)), "only": held(&course_reading::only(t, 2, 3)),
            })
        }
        "covered" => {
            let (t, notes, unit) = (text(input, "text"), text(input, "notes"), maybe(input, "unit"));
            let left: Vec<i32> = course_reading::uncovered(t, notes, unit).iter().map(|s| s.n).collect();
            json!({ "uncovered": left, "coverage": course_reading::coverage(t, notes, unit) })
        }
        "cited" => json!(course_reading::cited(text(input, "notes"), maybe(input, "unit"))),
        "mentions" => json!(course_reading::mentions(text(input, "text"), &words(input, "names"))),
        "search" => {
            let docs: Vec<Doc> = list(input, "docs")
                .iter()
                .map(|d| Doc { reference: word(&d[0]), title: word(&d[1]), text: word(&d[2]) })
                .collect();
            course_reading::search(&docs, text(input, "query"), size(input, "limit"))
                .iter()
                .map(|h| json!([h.reference, h.title, h.line, h.excerpt, h.score]))
                .collect()
        }
        "transcript" => {
            let pieces: Vec<Line> = list(input, "pieces").iter().map(line_at).collect();
            let t = Transcript::of(&pieces, size(input, "target"));
            json!({
                "lines": lines(&t.lines), "render": t.render("A video"), "plain": t.render(" "), "words": t.words(),
            })
        }
        "clock" => json!(transcript::clock(long(input, "ms"))),
        "cues" => lines(&transcript::parse(text(input, "text")).expect("captions read")),
        "ms" => match transcript::ms(text(input, "text")) {
            Ok(ms) => json!({ "ok": ms }),
            Err(_) => json!({ "throws": true }),
        },
        "frames" => {
            let frames: Vec<(i64, Vec<u8>)> = list(input, "frames")
                .iter()
                .map(|f| (f[0].as_i64().expect("a time"), unhex(f[1].as_str().expect("hex"))))
                .collect();
            json!(transcript::pick(&frames, double(input, "threshold"), long(input, "gap"), int(input, "max")))
        }
        "difference" => double_bits(transcript::difference(&unhex(text(input, "a")), &unhex(text(input, "b")))),
        op => panic!("no op {op:?}"),
    }
}

fn brief_ops(input: &Value) -> Value {
    match text(input, "op") {
        "system" => {
            json!(course_brief::system(text(input, "name"), text(input, "soul"), &course_at(input)))
        }
        "briefs" => {
            let c = course_at(input);
            let first = &c.chapters[0];
            let deep = course::Chapter { depth: 2, ..first.clone() };
            json!([
                course_brief::list(&c),
                course_brief::read(first, "No words."),
                course_brief::notes(&c, first),
                course_brief::consolidate(&c),
                course_brief::distil(&c),
                course_brief::replay_notes(&c, &c.replays[0]),
                course_brief::notes(&c, &deep)
            ])
        }
        "partBriefs" => {
            let (c, p, begun) = (course_at(input), part_at(input), flag(input, "begun"));
            json!([
                course_brief::notes_part(&c, &c.chapters[0], &p, begun),
                course_brief::replay_notes_part(&c, &c.replays[0], &p, begun)
            ])
        }
        "consolidatePart" => {
            json!(course_brief::consolidate_part(&course_at(input), text(input, "part"), flag(input, "begun")))
        }
        "distilPart" => {
            json!(course_brief::distil_part(&course_at(input), text(input, "part"), flag(input, "begun")))
        }
        "uncovered" => {
            let left: Vec<Section> = list(input, "left").iter().map(section_at).collect();
            json!([
                course_brief::uncovered("ch. 1", "The plan", &left),
                course_brief::uncovered_again("replay 2", "Ada vs Bo", &left, flag(input, "begun"))
            ])
        }
        "skill" => {
            let kind = text(input, "kind");
            let asked = RefCell::new(None);
            let system = course_brief::with_skill("The system.", kind, &|s: CourseSkill| {
                *asked.borrow_mut() = Some(s);
                " [skill]\n".to_string()
            });
            assert_eq!(*asked.borrow(), course_brief::skill(kind), "the skill whose words were asked for");
            json!({ "skill": course_brief::skill(kind).map(|s| format!("{s:?}")), "system": system })
        }
        "html" => {
            let chapters: Vec<ChapterDoc> = list(input, "chapters")
                .iter()
                .map(|d| ChapterDoc {
                    n: int(d, "n"),
                    title: text(d, "title").to_string(),
                    url: text(d, "url").to_string(),
                    text: text(d, "text").to_string(),
                    pictures: pairs(d, "pictures")
                        .into_iter()
                        .map(|(n, src)| (n.parse().expect("a number"), src))
                        .collect(),
                    notes: text(d, "notes").to_string(),
                })
                .collect();
            let replays: Vec<ReplayDoc> = list(input, "replays")
                .iter()
                .map(|d| ReplayDoc {
                    n: int(d, "n"),
                    players: text(d, "players").to_string(),
                    url: text(d, "url").to_string(),
                    text: text(d, "text").to_string(),
                    held_out: flag(d, "heldOut"),
                })
                .collect();
            json!(course_export::html(&course_at(input), &chapters, &replays, flag(input, "notes")))
        }
        "fileName" => json!(course_export::file_name(&course_at(input))),
        _ => reading_ops(input),
    }
}

/// `course-study`: a course studied a step and a part at a time, stopped and gone on from anywhere.
pub fn course_study(input: &Value) -> Value {
    match text(input, "op") {
        "next" => {
            let (c, watch) = (course_at(input), flag(input, "watch"));
            let next = study_queue::next(&c, watch);
            json!({
                "step": step(&next), "more": study_queue::more(&c, watch), "line": study_queue::line(&c, &next),
            })
        }
        "line" => json!(study_queue::line(&course_at(input), &step_at(input))),
        "failed" => written(&study_queue::failed(&course_at(input), int(input, "n"), text(input, "why"))),
        "replayFailed" => written(&study_queue::replay_failed(
            &course_at(input),
            int(input, "n"),
            text(input, "why"),
            flag(input, "giveUp"),
        )),
        "parts" => {
            let t = text(input, "text");
            let parts = |words| study_chunks::parts(t, words).iter().map(part).collect::<Vec<_>>();
            let next: Vec<Value> =
                [0, 1, 2, 3, 99].iter().map(|n| json!(study_chunks::next(t, *n).as_ref().map(part))).collect();
            json!({ "parts": parts(study_chunks::WORDS), "small": parts(60), "next": next })
        }
        "setBack" => json!(study_chunks::set_back(text(input, "notes"), int(input, "mark"))),
        "chunks" => {
            let c = course_at(input);
            json!({
                "consolidate": study_chunks::next_consolidate(&c), "distil": study_chunks::next_distil(&c),
                "parts": study_chunks::distil_parts(&c), "kinds": study_chunks::consolidate_parts(),
            })
        }
        "range" => {
            let p = text(input, "part");
            let range = study_chunks::range(p).map(|(k, a, b)| [k, a.to_string(), b.to_string()]);
            json!({ "range": range, "words": study_chunks::words(p) })
        }
        "retry" => {
            let m = text(input, "message");
            let kind = match study_chunks::kind(m, flag(input, "auth"), flag(input, "retryable")) {
                RetryKind::Wait => "WAIT",
                RetryKind::Retry => "RETRY",
                RetryKind::Block => "BLOCK",
            };
            json!({ "kind": kind, "offline": study_chunks::offline(m) })
        }
        "givesUp" => {
            let (kind, tries) = (retry_kind(text(input, "kind")), int(input, "tries"));
            json!([
                study_chunks::gives_up(kind, tries),
                study_chunks::unit_gives_up(kind, tries, text(input, "message"))
            ])
        }
        "waits" => list(input, "tries")
            .iter()
            .map(|t| json!(study_chunks::wait_ms(i32::try_from(t.as_i64().expect("a number")).expect("an Int"))))
            .collect(),
        "note" => json!(study_chunks::note(text(input, "why"), long(input, "minutes"))),
        "constants" => json!([
            study_queue::CAP_REACHED,
            study_queue::NOTHING_READ,
            study_queue::ATTEMPTS.to_string(),
            study_chunks::WORDS.to_string(),
            study_chunks::DISTIL_CHAPTERS.to_string(),
            study_chunks::DISTIL_REPLAYS.to_string(),
            study_chunks::WHOLE,
            study_chunks::TRIES.to_string(),
            study_chunks::LONGEST_MS.to_string(),
            study_chunks::LOGGED_OUT,
            course_reading::MIN_WORDS.to_string(),
            course_reading::SECTION_PART.to_string(),
            course_reading::LONGEST.to_string(),
            course_reading::EXCERPT.to_string(),
            transcript::MIN_GAP_MS.to_string(),
            transcript::MAX.to_string()
        ]),
        _ => brief_ops(input),
    }
}
