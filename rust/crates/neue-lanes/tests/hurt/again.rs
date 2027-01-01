//! What a reader read and writes again reads as the same thing, however broken the text it was given: a file opened and saved
//! must not be another file at the next opening. And a field no version of today knows comes back where the format says that it
//! does.
//!
//! Every file of `neue-core` that both reads a text and writes one stands in [`READERS`], or in [`NO_PAIR`] with why not:
//! `every_reader_that_writes_is_here` finds them in the source.

use std::collections::{BTreeMap, BTreeSet};
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;

use neue_core::json::{self, Object};
use neue_core::kotlin;
use neue_core::{
    ai, cards, companion, crash, deck, duel, kotlinx, operator, prep, present, shootout, siding, site, stored, sync,
    web, world, ydk,
};
use neue_parity::hurt::{self, Dice};
use neue_parity::{committed_dir, load_lane, read_manifest};
use serde_json::Value;

use super::{Found, WHERE, told, watch};

/// What is written of what was read, or why it cannot be; none where the text does not read.
type Again = Option<Result<String, String>>;

struct Reader {
    /// Its file in `neue-core/src`, and what reads there.
    name: &'static str,
    /// The lanes whose samples it is given.
    lanes: &'static [&'static str],
    /// Samples of its own beside those, where no lane has any.
    samples: &'static [&'static str],
    /// Where a field that nobody knows is kept: the topmost places, by the names that lead there.
    keeps: &'static [&'static str],
    again: fn(&str) -> Again,
}

/// Files with a reader and a writer that are no pair.
const NO_PAIR: &[(&str, &str)] = &[
    ("ai/remote/remote_pairing.rs", "a code is read, and what is written is the answer to it"),
    ("ai/web/html_text.rs", "a page's words, which are no page"),
    ("duel/lounge/lounge_decks.rs", "the text that came is kept as it came"),
    ("operator/operator_lock.rs", "read beside the messages it is about; what is no longer there is let go"),
    ("remote/player_pages.rs", "a page is read, and a word of an address written"),
    ("world/desk/world_address.rs", "one word of an address, percent signs and all"),
    ("ydk/base45.rs", "bytes, and no document: the lane `base45` holds both ways"),
];

/// What is found of a reader and known: the reader, what is wrong, what stands in the text, and why.
const KNOWN: &[(&str, &str, &str, &str)] = &[(
    "",
    "CANNOT BE WRITTEN",
    "",
    "a number past the largest there is, or `NaN`: Kotlin's reads it and cannot write it either",
)];

/// Readers whose own words may read as another thing once, and then stand: nothing in them was made by the app.
const SETTLES: &[(&str, &str)] = &[
    (
        "ai/report/book/book_suggestions.rs",
        "one that did not read is kept last, a bare word in it within marks, and may read then",
    ),
    (
        "ai/lint/rule.rs",
        "a rule that did not read is kept as it was, a bare word in it within marks, and may read then",
    ),
    ("ai/swarm/campaign.rs", "a name cut at its most letters, just after a space, loses the space"),
    ("ai/swarm/swarm_feed.rs", "two rows of one number, from two campaigns, change places"),
    (
        "duel/effects/fx_codec.rs",
        "a part that did not read is kept as it was, a bare word in it within marks, and may read then; one that is null goes",
    ),
    ("web/web_codec.rs", "two decks of one id change places, and an odd space at the end of an id goes"),
];

fn lines(all: impl Iterator<Item = Result<String, String>>) -> Result<String, String> {
    all.map(|line| line.map(|line| line + "\n")).collect()
}

fn object(text: &str) -> Option<Object> {
    json::parse(text).ok()?.as_object().cloned()
}

fn payload(of: Option<Object>) -> Result<String, String> {
    json::write(&json::Element::Object(of.unwrap_or_default())).map_err(|e| e.to_string())
}

/// What was written, where its reader takes no text of more than `most` letters: one that is longer once what it leaves out is said is
/// none of the app's, which writes none that long.
fn within(most: usize, written: Result<String, String>) -> Again {
    written.as_ref().map_or(true, |own| kotlin::length(own) <= most).then_some(written)
}

const READERS: &[Reader] = &[
    Reader {
        name: "ai/brain/brain_checks.rs read",
        lanes: &["ai-brain"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::brain::brain_checks::read(Some(t));
            Some(Ok(ai::brain::brain_checks::write(&v)))
        },
    },
    Reader {
        name: "ai/brain/insight/hypotheses.rs read",
        lanes: &["ai-insight"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::brain::insight::hypotheses::read(Some(t));
            Some(ai::brain::insight::hypotheses::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/brain/sleep/sleep.rs read_archive",
        lanes: &["sync-merges", "ai-sleep"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::brain::sleep::sleep::read_archive(Some(t))?;
            Some(ai::brain::sleep::sleep::write_archive(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/brain/sleep/sleep.rs read_marks",
        lanes: &["ai-sleep"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::brain::sleep::sleep::read_marks(Some(t))?;
            Some(ai::brain::sleep::sleep::write_marks(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/brain/sleep/sleep.rs read_record",
        lanes: &["ai-sleep"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::brain::sleep::sleep::read_record(Some(t))?;
            Some(ai::brain::sleep::sleep::write_record(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/brain/sleep/sleep_half.rs read",
        lanes: &[],
        samples: &[
            r#"{"n":3,"on":"c1 a-model","told":[{"ask":"p1","of":"ab12","said":"a lantern","used":{"input":12,"output":3,"costUsd":0.25}},{"ask":"p2","of":"cd34","said":"two\nlines"}]}"#,
        ],
        keeps: &[],
        again: |t| {
            let v = ai::brain::sleep::sleep_half::read(t)?;
            Some(ai::brain::sleep::sleep_half::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/chat.rs AiSession",
        lanes: &["ai-session"],
        samples: &[],
        keeps: &["/turns/*/extra", "/turns/*/parts/*/extra", "/turns/*/parts/*/input"],
        again: |t| {
            let v = kotlinx::decode::<ai::chat::AiSession>(t, &ai::chat::SESSION_JSON).ok()?;
            Some(kotlinx::encode(&v, &ai::chat::SESSION_JSON).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/code/code_package.rs read",
        lanes: &["ai-code"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::code::code_package::read(Some(t))?;
            Some(ai::code::code_package::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/code/code_package.rs read_manifest",
        lanes: &["ai-code"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::code::code_package::read_manifest(Some(t))?;
            Some(Ok(ai::code::code_package::write_manifest(&v)))
        },
    },
    Reader {
        name: "ai/code/code_reading.rs read",
        lanes: &["ai-code"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::code::code_reading::read(Some(t))?;
            Some(Ok(ai::code::code_reading::write(&v)))
        },
    },
    Reader {
        name: "ai/code/code_tools.rs read_admitted",
        lanes: &["ai-code"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::code::code_tools::read_admitted(Some(t));
            Some(ai::code::code_tools::write_admitted(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/course/course.rs read",
        lanes: &["course-kept"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::course::course::read(Some(t))?;
            Some(ai::course::course::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/course/page_snapshot.rs read",
        lanes: &["course-kept"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::course::page_snapshot::read(Some(t))?;
            Some(ai::course::page_snapshot::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/course/replay_library.rs read_index",
        lanes: &["course-replays"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::course::replay_library::read_index(Some(t));
            Some(ai::course::replay_library::write_index(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/crew/crew_awake.rs read",
        lanes: &[],
        samples: &[r#"{"swarms":true}"#],
        keeps: &[],
        again: |t| Some(Ok(ai::crew::crew_awake::write(ai::crew::crew_awake::read(Some(t))))),
    },
    Reader {
        name: "ai/better/skill_versions.rs read",
        lanes: &[],
        samples: &[
            r#"{"at":5,"by":"ai","how":"wrote","why":"it was missed twice","mode":"chat","session":"s1","text":"---\nname: pond-folding\n---\n\nFold.","over":"a1"}"#,
            r#"{"at":90,"by":"person","how":"deleted"}"#,
        ],
        // A version is written once and never again, so no field a newer app put in one is ever lost.
        keeps: &[],
        again: |t| {
            let v = ai::better::skill_versions::read(t)?;
            Some(ai::better::skill_versions::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/better/skill_versions.rs Here::read",
        lanes: &[],
        samples: &[r#"{"wrote":{"better/skills/pond-folding/5-a1b2c3d4e5f6.json":"a1b2c3"}}"#],
        keeps: &[],
        // One that does not read is kept beside before it is begun anew.
        again: |t| Some(ai::better::skill_versions::Here::read(t)?.write().map_err(|e| e.to_string())),
    },
    Reader {
        name: "ai/crew/crew_clearing.rs read",
        lanes: &[],
        samples: &[
            r#"{"id":"c1","conversation":"s1","run":"r1","began":5,"ended":90,"profile":"study","what":"a lantern","short":"done","input":12,"output":3,"costUsd":0.25}"#,
        ],
        keeps: &[],
        again: |t| {
            let v = ai::crew::crew_clearing::read(t);
            Some(lines(v.iter().map(|one| ai::crew::crew_clearing::line_of(one).map_err(|e| e.to_string()))))
        },
    },
    Reader {
        name: "ai/crew/crew_history.rs read",
        lanes: &["crew-log"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::crew::crew_history::read(Some(t))?;
            Some(ai::crew::crew_history::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/crew/crew_log.rs read",
        lanes: &["crew-log"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::crew::crew_log::read(t);
            Some(lines(v.iter().map(|one| ai::crew::crew_log::line(one).map_err(|e| e.to_string()))))
        },
    },
    Reader {
        name: "ai/crew/crew_review.rs readable",
        lanes: &["crew-review"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::crew::crew_review::readable(Some(t))?;
            Some(ai::crew::crew_review::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/crew/routes.rs read_seen",
        lanes: &["crew-profile"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::crew::routes::read_seen(Some(t));
            Some(ai::crew::routes::write_seen(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/crew/run_profile.rs decode",
        lanes: &["crew-profile"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::crew::run_profile::decode(Some(t));
            Some(ai::crew::run_profile::encode(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/crew/schedules.rs read",
        lanes: &["crew-schedules"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::crew::schedules::read(Some(t));
            Some(ai::crew::schedules::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/crew/schedules.rs read_confirmed",
        lanes: &["crew-schedules"],
        samples: &[r#"{"s1":"daily 08:30 study","s2":"weekly"}"#],
        keeps: &[],
        again: |t| {
            let v = ai::crew::schedules::read_confirmed(Some(t));
            Some(ai::crew::schedules::write_confirmed(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/drafts.rs read",
        lanes: &[],
        samples: &[
            r#"{"drafts":{"text|d-1":{"of":"d-1","words":{"title":{"text":"Lanterns first","base":"Lanterns","about":""}}}}}"#,
        ],
        keeps: &[],
        again: |t| Some(ai::drafts::write(&ai::drafts::read(t)?).map_err(|e| e.to_string())),
    },
    Reader {
        name: "ai/eval/mod.rs read",
        lanes: &["ai-eval"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::eval::read(Some(t));
            Some(ai::eval::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/evidence/ledger.rs read_or_none",
        lanes: &["sync-merges"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::evidence::ledger::read_or_none(Some(t))?;
            Some(ai::evidence::ledger::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/exam/author_exam.rs read",
        lanes: &["author-exam"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::exam::author_exam::read(Some(t));
            Some(ai::exam::author_exam::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/exam/author_exam.rs read_sitting",
        lanes: &["author-exam"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::exam::author_exam::read_sitting(Some(t), None)?;
            Some(ai::exam::author_exam::write_sitting(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/feedback/mod.rs read",
        lanes: &["ai-predict"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::feedback::read(Some(t));
            Some(Ok(ai::feedback::write(&v)))
        },
    },
    Reader {
        name: "ai/goal/asked.rs read",
        lanes: &[],
        samples: &[r#"{"decks":{"deck-1":{"g1":"Know the bell line"}}}"#],
        keeps: &[],
        again: |t| Some(Ok(ai::goal::asked::write(&ai::goal::asked::read(t)?))),
    },
    Reader {
        name: "ai/goal/manager.rs read",
        lanes: &[],
        samples: &[
            r#"{"deck":"d1","works":true,"first":"g-1","asked":"Learn the lanterns","goal":"plan","known":[{"key":"entry:e1","kind":"line","of":"lines","says":"The lantern first"}],"turns":4,"pieces":2}"#,
        ],
        keeps: &[],
        again: |t| Some(Ok(ai::goal::manager::write(&ai::goal::manager::read(t)?))),
    },
    Reader {
        name: "ai/goal/record.rs read",
        lanes: &[],
        samples: &[
            r#"{"deckId":"d1","goals":{"plan":{"words":"Know the plan by heart","part":"plan","weight":{"often":0.5,"from":"the opening odds"},"said":{"at":5},"why":"Every game turns on it","whyBy":"ai","reasoned":{"at":6},"proves":[{"kind":"entry","of":"plan","count":3}],"measureBy":"app","measured":{"at":5},"state":"dropped","outside":["why"],"ended":{"at":9,"why":"2 pieces of work in a row proved nothing new for it, at 1 of 3.","print":"p1"},"againAt":5,"stands":{"at":9},"madeAt":5,"tried":{"p-1":{"at":7,"run":"s-1","did":"The lantern first","found":["entry:e1"]},"p-2":{"at":8,"run":"s-1","refused":["It reached no board"],"outside":true}},"found":{"entry:e0":{"kind":"entry","of":"plan","says":"Hold the bell","at":5,"before":true,"gone":8},"entry:e1":{"kind":"entry","of":"plan","says":"Lead with the lantern","at":7,"play":{"id":"","kind":"CARD","title":"Lead with the lantern","cards":["Lantern"]}}}},"g-1":{"words":"Win going second","by":"person","said":{"theirs":2,"at":2},"stands":{"theirs":2,"at":2},"madeAt":2}},"nothingLeft":{"at":10,"why":"Nothing worthwhile is left.","print":"p1"}}"#,
        ],
        keeps: &[],
        again: |t| {
            let v = ai::goal::record::read(t)?;
            Some(ai::goal::record::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/lab/harness_variant.rs read",
        lanes: &["harness-lab"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::lab::harness_variant::read(t).ok()?;
            within(ai::lab::harness_variant::MAX_CHARS, ai::lab::harness_variant::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/lint/rule.rs read",
        lanes: &[],
        samples: &[
            r#"{"rules":{"rule-1":{"says":{"form":"move","against":"The Bell","againstId":"d2","going":"second","cards":["Lantern"],"out":["Lantern"],"in":["Saddle"],"words":"Not the lantern","quote":"never the lantern","proof":"run","theirs":true},"from":"noticed","made":5,"mistakes":[{"claim":{"texts":["The lantern draws 2 cards."],"title":"The lantern","cards":["Lantern"],"against":"The Bell","againstId":"d2","going":"second","plans":[{"going":"second","out":["Lantern"],"in":["Saddle"]}],"sources":["card_info"],"rulings":["Lantern"],"ran":["Lantern"],"theirs":true},"at":"playbook:line-2","why":"It was slow","when":4}],"yes":6,"hand":"off","handAt":7,"stopped":{"why":"It refused a proven one","claim":{"texts":["The lantern draws 2 cards."],"title":"The lantern","cards":["Lantern"],"against":"The Bell","againstId":"d2","going":"second","plans":[{"going":"second","out":["Lantern"],"in":["Saddle"]}],"sources":["card_info"],"rulings":["Lantern"],"ran":["Lantern"],"theirs":true},"proved":true,"when":8},"refused":{"playbook:line-3":{"at":"playbook:line-3","held":"{}","words":"No","alone":true,"times":2,"when":9,"back":10}},"watched":{"siding:m1":{"at":"siding:m1"}},"more":3},"rule-2":{"says":{}}},"reminders":{"r-1":{"words":"Count to five","sort":"count","person":true,"when":3,"gone":4}},"wrote":{"m1:first":{"print":"a1","when":5}}}"#,
        ],
        keeps: &[""],
        again: |t| {
            let v = ai::lint::rule::read(Some(t))?;
            Some(ai::lint::rule::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/memory/remembered.rs read",
        lanes: &[],
        samples: &[
            r#"{"marks":[{"id":"m-1","chat":"s-1","at":5,"wrote":["a1b2c3"],"took":["Owns two sleeves"]},{"id":"m-2","chat":"s-2","at":6,"over":true}]}"#,
        ],
        keeps: &[],
        again: |t| {
            Some(ai::memory::remembered::write(&ai::memory::remembered::read(Some(t))?).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/meta/field_store.rs decode",
        lanes: &["field-store"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::meta::field_store::decode(t)?;
            Some(ai::meta::field_store::encode(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/playbook/playbook.rs read",
        lanes: &["ai-playbook", "sync-merges"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::playbook::playbook::read(Some(t), "d")?;
            Some(ai::playbook::playbook::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/predict/predictions.rs read_or_none",
        lanes: &["ai-predict", "sync-merges"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::predict::predictions::read_or_none(Some(t))?;
            Some(ai::predict::predictions::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/proposals/proposals.rs read_book",
        lanes: &["ai-proposals"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::proposals::proposals::read_book(t)?;
            Some(ai::proposals::proposals::encode(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/questions/siding.rs read",
        lanes: &[],
        samples: &[
            r#"{"out":[900000001,900000001],"in":[900000007,900000008],"note":"They clear the field.","outCopies":[{"card":900000001,"at":[0,2]}],"inCopies":[{"card":900000007,"at":[0]}],"ais":true}"#,
        ],
        keeps: &[],
        again: |t| {
            let v = ai::questions::siding::read(t)?;
            Some(ai::questions::siding::encode(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/questions/doing.rs read",
        lanes: &[],
        samples: &[
            r#"{"taken":[{"deck":"d1","id":"q-1","at":9,"to":"p1","stands":"due"},{"deck":"","id":"q-2","at":10,"to":"p2","stands":"done","made":["plan-1","c1/3"]},{"deck":"d1","id":"q-3","at":11,"to":"p3","stands":"failed","why":"The plan was changed since."}]}"#,
        ],
        keeps: &[],
        again: |t| {
            let v = ai::questions::doing::read(t)?;
            Some(ai::questions::doing::encode(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/questions/tray.rs read",
        lanes: &[],
        samples: &[
            r#"{"deckId":"d1","questions":{"q-1":{"id":"q-1","at":5,"claim":"Going first, the Lantern line loses to the Bell","why":"It lost twice.","for":[{"text":"Lost in 3 of 4","from":"duel_moves","at":5}],"against":[{"text":"Won once","outside":true,"at":6}],"changes":"The plan against the Bell.","does":{"kind":"plan","of":"m1:first","data":"{\"in\":[1]}","key":"in: 1","was":"{}","deck":"p1"},"by":{"who":"crew","run":"c1","task":"t1"},"outside":["a page"],"like":["q-2"],"unlike":"The other way round","events":[{"at":7,"kind":"yes","words":"Yes, always","on":"desk-1","via":"desk","to":"p"},{"at":8,"kind":"done","on":"desk-1","made":["m1"]}]},"q-2":{"id":"q-2","at":4,"claim":"The Loom stays"}}}"#,
        ],
        keeps: &[],
        again: |t| {
            let v = ai::questions::tray::read(t)?;
            Some(ai::questions::tray::encode(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/questions/doing.rs read",
        lanes: &[],
        samples: &[
            r#"{"taken":[{"deck":"d1","id":"q1","at":7,"to":"The lantern is right","stands":"stuck","made":["entry:e1"],"why":"The disk took nothing"}]}"#,
        ],
        keeps: &[],
        again: |t| {
            let v = ai::questions::doing::read(t)?;
            Some(ai::questions::doing::encode(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/questions/tray.rs read",
        lanes: &[],
        samples: &[
            r#"{"deckId":"d1","questions":{"q1":{"id":"q1","at":5,"claim":"Side the lantern out going second","why":"It is slow","for":[{"text":"It lost three","from":"games","outside":true,"at":5}],"against":[{"text":"It won one"}],"changes":"One entry","does":{"kind":"entry","of":"lines","data":"{}","key":"k1","was":"w1","deck":"p1"},"by":{"who":"claude","run":"s-1","task":"t1"},"outside":["a page"],"like":["q0"],"unlike":"It is about going second","events":[{"at":7,"kind":"yes","words":"Yes","on":"device-1","via":"phone","to":"x1","made":["entry:e1"]}]}}}"#,
        ],
        keeps: &[],
        again: |t| {
            let v = ai::questions::tray::read(t)?;
            Some(ai::questions::tray::encode(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/remote/remote_devices.rs read",
        lanes: &["remote-messages"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::remote::remote_devices::read(Some(t));
            Some(ai::remote::remote_devices::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/remote/remote_feed.rs decode",
        lanes: &["remote-feed"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::remote::remote_feed::decode(t)?;
            Some(ai::remote::remote_feed::encode(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/remote/remote_mail.rs read",
        lanes: &["remote-mail"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::remote::remote_mail::read(Some(t))?;
            within(ai::remote::remote_messages::MOST * 2, ai::remote::remote_mail::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/remote/remote_mail.rs read_replies",
        lanes: &["remote-mail"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::remote::remote_mail::read_replies(Some(t));
            Some(ai::remote::remote_mail::write_replies(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/remote/remote_mail.rs read_sealed",
        lanes: &["remote-mail"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::remote::remote_mail::read_sealed(Some(t))?;
            Some(ai::remote::remote_mail::write_sealed(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/remote/remote_mail.rs read_seen",
        lanes: &["remote-mail"],
        samples: &[r#"{"phone":5,"tablet":1766600000000}"#],
        keeps: &[],
        again: |t| {
            let v = ai::remote::remote_mail::read_seen(Some(t));
            Some(ai::remote::remote_mail::write_seen(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/remote/remote_messages.rs decode",
        lanes: &["remote-messages"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::remote::remote_messages::decode(t)?;
            within(
                ai::remote::remote_messages::MOST,
                ai::remote::remote_messages::encode(&v).map_err(|e| e.to_string()),
            )
        },
    },
    Reader {
        name: "ai/report/book/book_notes.rs read",
        lanes: &["guide-suggestions", "guide-book"],
        samples: &[],
        keeps: &[""],
        again: |t| {
            let v = ai::report::book::book_notes::read(Some(t));
            Some(ai::report::book::book_notes::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/report/book/book_suggestions.rs read",
        lanes: &["guide-suggestions"],
        samples: &[],
        keeps: &["/items/*"],
        again: |t| {
            let v = ai::report::book::book_suggestions::read(Some(t));
            Some(ai::report::book::book_suggestions::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/report/book/chapter_past.rs read",
        lanes: &[],
        samples: &[
            r#"{"version":1,"kept":{"c1@5":{"chapter":"c1","at":5,"by":"write_chapter","text":{"id":"c1","title":"High water","summary":"a lantern","sections":[{"id":"s1","title":"The tide","blocks":[{"type":"text","text":"It comes in twice.","id":"b1"},{"type":"later","id":"b2","words":"of a later app"}]}]}},"c1@90":{"chapter":"c1","at":90,"by":"remove_chapter","text":{"id":"c1","title":"Low water"}}},"left":{"c1":"00c0ffee"}}"#,
        ],
        keeps: &[],
        again: |t| {
            let v = ai::report::book::chapter_past::read(Some(t))?;
            Some(ai::report::book::chapter_past::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/report/book/guide_book.rs read",
        lanes: &["guide-writer"],
        samples: &[],
        keeps: &["/chapters/*/sections/*/blocks/*/captions", "/chapters/*/sections/*/blocks/*/mobileCards"],
        again: |t| {
            let v = ai::report::book::guide_book::read(Some(t))?;
            Some(ai::report::book::guide_book::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/report/book/guide_home.rs parse",
        lanes: &["guide-home"],
        samples: &[],
        keeps: &["/finish"],
        again: |t| {
            let v = ai::report::book::guide_home::parse(t)?;
            Some(ai::report::book::guide_home::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/report/night/own.rs read",
        lanes: &[],
        samples: &[
            r#"{"since":5,"owed":{"path":"nights/d1/1.json","text":"{}"},"decks":{"d1":{"to":9,"marks":{"c1/wrote":{"n":3,"from":2,"told":[1,3]}},"settled":["q1@7"],"goals":{"plan":2}}},"written":[{"path":"nights/d1/1.json","print":"p1","at":9}]}"#,
        ],
        keeps: &[],
        again: |t| {
            let v = ai::report::night::own::read(t)?;
            Some(ai::report::night::own::encode(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/report/night/own.rs Seen::read",
        lanes: &[],
        samples: &[r#"{"paths":["nights/d1/1.json","nights/d1/2.json"]}"#],
        keeps: &[],
        again: |t| {
            let v = ai::report::night::own::Seen::read(t)?;
            Some(v.encode().map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/report/night/report.rs read",
        lanes: &[],
        samples: &[
            r#"{"id":"150-96286072d95f","deck":"d1","on":"device-1","onName":"Desk","from":100,"to":150,"runs":[{"from":{"kind":"crew","of":"c1","n":1},"log":"log-1","begun":100,"how":"over","why":"its provider did not answer for a day","tasks":2,"done":1}],"lines":[{"part":"changed","what":"line","n":2,"items":[{"id":"e1","how":"new","name":"The lantern first","proven":true}],"whose":"ai","outside":true,"at":120,"from":{"kind":"crew","of":"c1","n":1},"undoes":1}],"cost":{"dollars":0.25,"plan":1,"unpriced":2},"unread":[{"from":{"kind":"tray","of":"d1"},"hides":["waits"]}],"aims":[{"id":"plan","words":"Know the plan","by":"person","before":1,"proven":2,"of":3,"state":"open","ended":"","next":"The mirror","tried":2}]}"#,
        ],
        keeps: &[],
        again: |t| {
            // It is read only where it belongs.
            let of = object(t)?;
            let word = |key: &str| of.get(key).and_then(json::Element::content).unwrap_or_default();
            let path = format!("{}/{}.json", ai::report::night::report::dir(word("deck")), word("id"));
            let v = ai::report::night::report::read(&path, t)?;
            Some(ai::report::night::report::encode(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/report/reader_guide.rs read",
        lanes: &["guide-facts", "guide-book"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::report::reader_guide::read(Some(t))?;
            Some(ai::report::reader_guide::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/report/session_report.rs read_or_none",
        lanes: &["session-report"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::report::session_report::read_or_none(Some(t))?;
            Some(ai::report::session_report::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/seminar/seminar_codec.rs read",
        lanes: &["seminars"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::seminar::seminar_codec::read(Some(t))?;
            Some(ai::seminar::seminar_codec::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/swarm/campaign.rs read",
        lanes: &["swarm-campaign"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::swarm::campaign::read(Some(t))?;
            Some(ai::swarm::campaign::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/swarm/campaign_log.rs read",
        lanes: &["swarm-campaign"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::swarm::campaign_log::read(Some(t));
            Some(lines(v.iter().map(|one| ai::swarm::campaign_log::line(one).map_err(|e| e.to_string()))))
        },
    },
    Reader {
        name: "ai/swarm/day_stop.rs read",
        lanes: &[],
        samples: &[r#"{"cents":2050}"#],
        keeps: &[],
        again: |t| {
            Some(ai::swarm::day_stop::write(&ai::swarm::day_stop::read(Some(t)).ok()??).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/swarm/keep/chapter.rs read",
        lanes: &[],
        samples: &[
            r#"[{"chapter":"opening","stamp":"a1b2","rests":[{"id":"line-1","print":"p1"}],"at":5,"theirs":true},{"chapter":"side","stamp":"c3"}]"#,
        ],
        keeps: &[],
        again: |t| {
            let v = ai::swarm::keep::chapter::read(Some(t)).ok()?;
            Some(ai::swarm::keep::chapter::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/swarm/keep/draft.rs read",
        lanes: &["swarm-keep"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::swarm::keep::draft::read(Some(t))?;
            Some(ai::swarm::keep::draft::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/swarm/keep/keep_journal.rs read",
        lanes: &["swarm-journal"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::swarm::keep::keep_journal::read(Some(t));
            Some(lines(v.iter().map(|one| ai::swarm::keep::keep_journal::line(one).map_err(|e| e.to_string()))))
        },
    },
    Reader {
        name: "ai/swarm/measure/gate_ledger.rs read",
        lanes: &["swarm-measure"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::swarm::measure::gate_ledger::read(Some(t));
            Some(lines(v.iter().map(|one| ai::swarm::measure::gate_ledger::line(one).map_err(|e| e.to_string()))))
        },
    },
    Reader {
        name: "ai/swarm/swarm_feed.rs decode",
        lanes: &["remote-feed"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::swarm::swarm_feed::decode(Some(t))?;
            Some(ai::swarm::swarm_feed::encode(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/swarm/swarm_feed.rs decode_page",
        lanes: &["remote-feed"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::swarm::swarm_feed::decode_page(Some(t));
            Some(ai::swarm::swarm_feed::encode_page(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "ai/trace/run_trace.rs read",
        lanes: &["ai-trace"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ai::trace::run_trace::read(t);
            Some(lines(v.iter().map(|one| ai::trace::run_trace::line(one).map_err(|e| e.to_string()))))
        },
    },
    Reader {
        name: "cards/banlist_store.rs decode",
        lanes: &["stored-docs"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = cards::banlist_store::decode(t)?;
            Some(cards::banlist_store::encode(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "cards/region_check.rs decode",
        lanes: &["stored-docs"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = cards::region_check::decode(t)?;
            Some(cards::region_check::encode(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "companion/session.rs CompanionSession::read",
        lanes: &[],
        samples: &[
            r#"{"version":1,"timer":{"minutes":45,"extension":3,"bankedMs":61000,"started":{"elapsed":12000,"wall":1766600000000}},"history":[{"totals":{"you":8000,"opponent":6500},"seconds":90},{"totals":{"you":5200,"opponent":6500,"game":2},"seconds":31}],"notes":"a lantern","savedDeckId":"d1","look":"ink"}"#,
        ],
        keeps: &[],
        again: |t| {
            let v = companion::session::CompanionSession::read(t).ok()?;
            Some(v.write().map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "crash/crash_entry.rs decode",
        lanes: &["crash-journal"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = crash::crash_entry::crash_journal::decode(t)?;
            Some(Ok(crash::crash_entry::crash_journal::encode(&v)))
        },
    },
    Reader {
        name: "crash/crash_status.rs decode",
        lanes: &["crash-status"],
        samples: &[r#"{"1.2.16":"old","1.2.17":"new, and two\nlines"}"#],
        keeps: &[],
        again: |t| {
            let v = crash::crash_status::release_notes_book::decode(Some(t));
            Some(Ok(crash::crash_status::release_notes_book::encode(&v)))
        },
    },
    Reader {
        name: "deck/deck_groups_codec.rs read",
        lanes: &["deck-groups", "ydk"],
        samples: &[],
        keeps: &[""],
        again: |t| {
            let v = object(t)?;
            Some(payload(deck::deck_groups_codec::write(Some(&v), &deck::deck_groups_codec::read(Some(&v)))))
        },
    },
    Reader {
        name: "deck/deck_versions.rs decode",
        lanes: &["deck-versions"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = deck::deck_versions::decode(t)?;
            Some(deck::deck_versions::encode(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "duel/ai/combos.rs ComboBook::read",
        lanes: &["goldfish-combos"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = duel::ai::combos::ComboBook::read(t)?;
            Some(Ok(v.encode()))
        },
    },
    Reader {
        name: "duel/coach/review.rs decode",
        lanes: &["misplay-words"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = duel::coach::review::decode(t)?;
            Some(duel::coach::review::encode(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "duel/effects/fx_asks.rs FxAsked::decode",
        lanes: &["fx-library"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = duel::effects::fx_asks::FxAsked::decode(Some(t));
            Some(Ok(v.encode()))
        },
    },
    Reader {
        name: "duel/effects/fx_codec.rs FxCodec::decode",
        lanes: &["fx-codec"],
        samples: &[],
        keeps: &[
            "/effects/*/condition",
            "/effects/*/condition/*",
            "/effects/*/cost/*/op/n",
            "/effects/*/cost/*/op/n/*",
        ],
        again: |t| {
            let v = duel::effects::fx_codec::FxCodec::decode(t)?;
            Some(Ok(duel::effects::fx_codec::FxCodec::encode(&v)))
        },
    },
    Reader {
        name: "duel/effects/fx_library.rs FxReview::decode",
        lanes: &["fx-library"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = duel::effects::fx_library::FxReview::decode(Some(t))?;
            Some(Ok(v.encode()))
        },
    },
    Reader {
        name: "duel/effects/fx_trust.rs FxPlayed::decode",
        lanes: &["fx-library"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = duel::effects::fx_trust::FxPlayed::decode(Some(t));
            Some(Ok(v.encode()))
        },
    },
    Reader {
        name: "duel/effects/goldfish/goldfish_result.rs GoldfishDoc::read",
        lanes: &["goldfish-store"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = duel::effects::goldfish::goldfish_result::GoldfishDoc::read(t)?;
            Some(v.encode().map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "duel/effects/goldfish/goldfish_result.rs GoldfishResult::decode",
        lanes: &["goldfish-store"],
        samples: &[],
        keeps: &["/target/all/*", "/target/all/*/where"],
        again: |t| {
            let v = duel::effects::goldfish::goldfish_result::GoldfishResult::decode(t)?;
            Some(v.encode().map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "duel/effects/goldfish/goldfish_result.rs decode_target",
        lanes: &["goldfish-store", "goldfish-board"],
        samples: &[],
        keeps: &["/all/*/where"],
        again: |t| {
            let v = duel::effects::goldfish::goldfish_result::decode_target(t)?;
            Some(duel::effects::goldfish::goldfish_result::encode_target(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "duel/house_rulings.rs HouseRulingBook::read",
        lanes: &["duel-table"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = duel::house_rulings::HouseRulingBook::read(t)?;
            Some(Ok(v.encode()))
        },
    },
    Reader {
        name: "duel/log.rs DuelCodec::decode",
        lanes: &["duel-codec"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = duel::log::DuelCodec::decode(t)?;
            Some(duel::log::DuelCodec::encode(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "duel/lounge/lounge_wire.rs decode",
        lanes: &["lounge-wire"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = duel::lounge::lounge_wire::decode(t)?;
            within(duel::lounge::lounge_wire::MAX_IN, duel::lounge::lounge_wire::encode(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "duel/mapper/board_library.rs decode",
        lanes: &["duel-stores", "world-kept"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = duel::mapper::board_library::decode(t)?;
            Some(v.encode().map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "duel/mapper/mapper.rs decode_run",
        lanes: &["mapper-library", "mapper-files"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = duel::mapper::mapper::decode_run(t)?;
            Some(v.encode().map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "duel/mapper/mapper_files.rs decode_presets",
        lanes: &["mapper-files"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = duel::mapper::mapper_files::decode_presets(t)?;
            Some(v.encode().map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "duel/mapper/mapper_files.rs decode_starters",
        lanes: &["mapper-files", "mapper-library"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = duel::mapper::mapper_files::decode_starters(t)?;
            Some(v.encode().map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "duel/mapper/puzzle/map_puzzle.rs decode",
        lanes: &["duel-stores"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = duel::mapper::puzzle::map_puzzle::decode(t)?;
            Some(duel::mapper::puzzle::map_puzzle::encode(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "duel/mapper/stress/stress_suite.rs decode",
        lanes: &["duel-stores"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = duel::mapper::stress::stress_suite::decode(t)?;
            Some(v.encode().map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "duel/mapper/train/gate_set.rs decode",
        lanes: &["train-loop"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = duel::mapper::train::gate_set::decode(t)?;
            Some(v.encode().map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "duel/mapper/train/train_ladder.rs decode",
        lanes: &["train-loop"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = duel::mapper::train::train_ladder::decode(t)?;
            Some(v.encode().map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "duel/mapper/train/train_loop.rs decode_state",
        lanes: &["train-loop"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = duel::mapper::train::train_loop::decode_state(t)?;
            Some(v.encode().map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "duel/matches/series/nights.rs read",
        lanes: &[],
        samples: &[
            r#"{"deck":"d1","base":{"print":"p1","at":5,"lines":[{"id":"line-1","title":"The lantern first","needs":[900000001],"cards":[900000001,900000002]}]},"weighed":{"print":"p1","at":5,"lines":[{"id":"line-1","title":"The lantern first","needs":[900000001],"cards":[900000001,900000002]}]},"former":[{"id":"line-0","needs":[],"cards":[900000003]}],"declared":2,"running":{"at":6,"before":{"print":"p1","at":5,"lines":[{"id":"line-1","title":"The lantern first","needs":[900000001],"cards":[900000001,900000002]}]},"after":{"print":"p1","at":5,"lines":[{"id":"line-1","title":"The lantern first","needs":[900000001],"cards":[900000001,900000002]}]},"search":"v3","field":[{"deck":"d2","name":"The Bell","print":"p2"}],"deals":[{"opponent":0,"seed":-7,"opener":1,"before":[{"first":0,"winner":1,"how":"life points","turns":4}],"after":[{"first":0,"winner":1,"how":"life points","turns":4}]}]},"nights":{"n1":{"at":6,"ended":9,"print":"p1","search":"v3","answer":"better","ahead":5,"behind":1,"even":18,"low":0.125,"high":0.5,"since":2,"wonBefore":10,"wonAfter":14,"came":["The lantern first"],"went":["The bell first"],"field":["The Bell"],"losses":[{"deck":"d2","name":"The Bell","first":true,"lost":3,"of":8,"turned":1,"games":[{"seed":-7,"opener":1,"game":2,"turns":5}]}]}}}"#,
        ],
        keeps: &[],
        again: |t| Some(Ok(duel::matches::series::nights::write(&duel::matches::series::nights::read(t)?))),
    },
    Reader {
        name: "duel/matches/series/nights.rs Switch::read",
        lanes: &[],
        samples: &[r#"{"on":false}"#, "{}"],
        keeps: &[],
        again: |t| Some(Ok(duel::matches::series::nights::Switch::read(Some(t))?.write())),
    },
    Reader {
        name: "duel/matches/series/playbook_series_record.rs read",
        lanes: &["match-series"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = duel::matches::series::playbook_series_record::read(Some(t))?;
            Some(Ok(duel::matches::series::playbook_series_record::write(&v)))
        },
    },
    Reader {
        name: "duel/matches/series/series_compare.rs decode",
        lanes: &["match-series"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = duel::matches::series::series_compare::decode(t)?;
            Some(duel::matches::series::series_compare::encode(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "duel/net/duel_wire.rs decode",
        lanes: &["duel-wire"],
        samples: &[],
        keeps: &["/actions/*"],
        again: |t| {
            let v = duel::net::duel_wire::decode(t)?;
            Some(duel::net::duel_wire::encode(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "duel/net/net_match.rs read_table",
        lanes: &[],
        samples: &[
            r#"{"duel":"d1","port":4000,"secret":7,"token":"made-up","windows":"all","game":2,"host":{"main":[900000001,900000001],"extra":[],"side":[900000002]},"guest":{"main":[900000003]},"plays":true,"before":{"bestOf":3,"wins":[1,0],"games":1}}"#,
        ],
        keeps: &[],
        again: |t| Some(Ok(duel::net::net_match::write_table(&duel::net::net_match::read_table(t)?))),
    },
    Reader {
        name: "duel/net/net_match.rs read_own",
        lanes: &[],
        samples: &[
            r#"{"duel":"d1","before":{"bestOf":3,"wins":[1,0],"games":1},"one":{"main":[900000001,900000001],"extra":[],"side":[900000002]},"two":{"main":[900000003]},"oneSided":{"main":[900000002,900000001],"side":[900000001]}}"#,
        ],
        keeps: &[],
        again: |t| Some(Ok(duel::net::net_match::write_own(&duel::net::net_match::read_own(t)?))),
    },
    Reader {
        name: "duel/net/pair_code.rs decode",
        lanes: &[],
        samples: &["6M00-2EAG-NG1K9", "0C80-0AGG-NG00Z"],
        keeps: &[],
        again: |t| {
            let v = duel::net::pair_code::decode(t)?;
            Some(duel::net::pair_code::encode(&v).ok_or("nothing".into()))
        },
    },
    Reader {
        name: "duel/record/duel_results.rs decode",
        lanes: &["duel-records"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = duel::record::duel_results::decode(t)?;
            Some(Ok(duel::record::duel_results::encode(&v)))
        },
    },
    Reader {
        name: "duel/search/ladder/ladder.rs read",
        lanes: &["ladder-book"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = duel::search::ladder::ladder::read(t)?;
            Some(Ok(duel::search::ladder::ladder::encode(&v)))
        },
    },
    Reader {
        name: "duel/search/search_version.rs decode",
        lanes: &["ladder-book"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = duel::search::search_version::decode(t)?;
            Some(duel::search::search_version::encode(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "json.rs parse",
        lanes: &["ydk", "ai-session"],
        samples: &[],
        keeps: &["", "/*"],
        again: |t| {
            let v = json::parse(t).ok()?;
            Some(json::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "operator/decision_log.rs read_changes",
        lanes: &["operator-decisions"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = operator::decision_log::read_changes(Some(t));
            Some(Ok(operator::decision_log::write_changes(&v, &[], 0)))
        },
    },
    Reader {
        name: "operator/operator_digest.rs Marks::read",
        lanes: &["operator-digest"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = operator::operator_digest::Marks::read(Some(t));
            Some(Ok(v.write()))
        },
    },
    Reader {
        name: "operator/operator_inbox.rs decode_ai",
        lanes: &["operator-inbox", "operator-channel"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = operator::operator_inbox::decode_ai(Some(t));
            Some(Ok(operator::operator_inbox::encode_ai(&v)))
        },
    },
    Reader {
        name: "operator/operator_inbox.rs read_readers",
        lanes: &["operator-inbox"],
        samples: &[r#"{"claude":{"cursor":5,"at":7},"two words":{"cursor":1,"at":2,"every":3600000}}"#],
        keeps: &[],
        again: |t| {
            let v = operator::operator_inbox::read_readers(Some(t));
            Some(Ok(operator::operator_inbox::write_readers(&v)))
        },
    },
    Reader {
        name: "operator/operator_log.rs OperatorAlive::decode",
        lanes: &["operator-log"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = operator::operator_log::OperatorAlive::decode(t)?;
            Some(Ok(v.encode()))
        },
    },
    Reader {
        name: "operator/operator_log.rs OperatorRefusal::read",
        lanes: &["operator-log"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = operator::operator_log::OperatorRefusal::read(t);
            Some(lines(v.iter().map(|one| Ok(one.line()))))
        },
    },
    Reader {
        name: "operator/operator_log.rs read",
        lanes: &["operator-log"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = operator::operator_log::read(t);
            Some(lines(v.iter().map(|one| Ok(operator::operator_log::line(one)))))
        },
    },
    Reader {
        name: "operator/run_hours.rs RunHours::read",
        lanes: &["operator-measures"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = operator::run_hours::RunHours::read(Some(t));
            Some(Ok(v.write()))
        },
    },
    Reader {
        name: "prep/next_round.rs read",
        lanes: &[],
        samples: &[r#"{"event":"ev-1","against":"Glass Heron","deck":"d-1"}"#],
        keeps: &[],
        again: |t| Some(prep::next_round::write(&prep::next_round::read(t)?).map_err(|e| e.to_string())),
    },
    Reader {
        name: "present/present_codec.rs decode",
        lanes: &["present-codec"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = present::present_codec::decode(Some(t))?;
            Some(present::present_codec::encode(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "present/profile_plan.rs ProfilePlan::read",
        lanes: &["profile-plan"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = present::profile_plan::ProfilePlan::read(t).ok()?;
            Some(v.write().map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "present/record/take.rs decode",
        lanes: &["take-log"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = present::record::take::decode(Some(t))?;
            Some(present::record::take::encode(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "shootout/store/shootout_log.rs decode",
        lanes: &["shootout-store"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = shootout::store::shootout_log::decode(Some(t))?;
            Some(shootout::store::shootout_log::encode(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "shootout/store/shootout_priors.rs decode",
        lanes: &["shootout-store"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = shootout::store::shootout_priors::decode(Some(t))?;
            Some(shootout::store::shootout_priors::encode(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "shootout/teach/judge_ablation.rs decode",
        lanes: &["shootout-store"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = shootout::teach::judge_ablation::decode(Some(t))?;
            Some(shootout::teach::judge_ablation::encode(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "siding/deck_siding.rs read",
        lanes: &["siding", "siding-edits", "ydk"],
        samples: &[],
        keeps: &[""],
        again: |t| {
            let v = object(t)?;
            Some(payload(siding::deck_siding::write(Some(&v), &siding::deck_siding::read(Some(&v)))))
        },
    },
    Reader {
        name: "site/site_publish.rs read",
        lanes: &["site-publish"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = site::site_publish::read(Some(t));
            Some(site::site_publish::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "stored/documents.rs neue_ui",
        lanes: &["stored-docs"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = Some(stored::documents::neue_ui(Some(t))).filter(|r| r.readable)?.value;
            Some(stored::documents::neue_ui_text(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "stored/documents.rs pool_record",
        lanes: &["stored-docs"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = stored::documents::pool_record(Some(t))?;
            Some(stored::documents::pool_record_text(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "stored/documents.rs prep",
        lanes: &["stored-docs"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = Some(stored::documents::prep(Some(t))).filter(|r| r.readable)?.value;
            Some(stored::documents::prep_text(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "stored/documents.rs webs",
        lanes: &["stored-docs", "deck-web"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = Some(stored::documents::webs(Some(t))).filter(|r| r.readable)?.value;
            Some(stored::documents::webs_text(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "sync/synced_deck.rs read",
        lanes: &["sync-items"],
        samples: &[],
        keeps: &["/extended"],
        again: |t| {
            let v = sync::synced_deck::read(t.as_bytes())?;
            Some(v.text().map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "web/web_codec.rs read",
        lanes: &["webs"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = web::web_codec::read(t)?;
            Some(web::web_codec::write(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "world/apps/app_codec.rs decode",
        lanes: &["present-codec"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = world::apps::app_codec::decode(Some(t), "app")?;
            Some(world::apps::app_codec::encode(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "world/desk/desk_codec.rs decode",
        lanes: &["world-desk"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = world::desk::desk_codec::decode(Some(t));
            Some(world::desk::desk_codec::encode(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "world/world_codec.rs decode",
        lanes: &["world-kept", "world-boards", "world-home"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = world::world_codec::decode(Some(t))?;
            Some(world::world_codec::encode(&v).map_err(|e| e.to_string()))
        },
    },
    Reader {
        name: "world/world_codec.rs events",
        lanes: &["world-kept", "world-boards"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = world::world_codec::events(Some(t));
            Some(lines(v.iter().map(|one| Ok(world::world_codec::line(one)))))
        },
    },
    Reader {
        name: "world/world_graph.rs WorldGraph::parse",
        lanes: &["world-boards", "world-decks"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = world::world_graph::WorldGraph::parse(t).ok()?;
            Some(Ok(v.encode()))
        },
    },
    Reader {
        name: "world/world_show.rs WorldChart::parse",
        lanes: &["world-boards", "world-decks"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = world::world_show::WorldChart::parse(t).ok()?;
            Some(Ok(v.encode()))
        },
    },
    Reader {
        name: "world/world_show.rs WorldStat::parse",
        lanes: &["world-boards", "world-hands"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = world::world_show::WorldStat::parse(t).ok()?;
            Some(Ok(v.encode()))
        },
    },
    Reader {
        name: "world/world_show.rs WorldTable::parse",
        lanes: &["world-boards", "world-hands"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = world::world_show::WorldTable::parse(t).ok()?;
            Some(Ok(v.encode()))
        },
    },
    Reader {
        name: "ydk/ydk_codec.rs parse",
        lanes: &["ydk"],
        samples: &[],
        keeps: &[],
        again: |t| {
            let v = ydk::ydk_codec::parse(t).document;
            Some(ydk::ydk_codec::write_document(&v).map_err(|e| e.to_string()))
        },
    },
];

/// Every text of a lane's cases, asked and answered, that is a document.
fn documents(lane: &str) -> BTreeSet<String> {
    fn within(v: &Value, out: &mut BTreeSet<String>) {
        match v {
            Value::String(s) if s.len() < 60_000 && (s.starts_with(['{', '[', '#']) || s.contains('\n')) => {
                out.insert(s.clone());
            }
            Value::Array(all) => all.iter().for_each(|v| within(v, out)),
            Value::Object(all) => all.values().for_each(|v| within(v, out)),
            _ => {}
        }
    }
    let dir = committed_dir();
    let lane = load_lane(&dir, &read_manifest(&dir).expect("the fixtures' list"), lane).expect("a lane");
    let mut out = BTreeSet::new();
    for case in &lane.cases {
        within(&case.input, &mut out);
        within(&case.expect, &mut out);
    }
    out
}

/// What a document names at its top: its keys, or those of what it is a list of.
fn names(text: &str) -> BTreeSet<String> {
    let first = text.lines().next().unwrap_or_default();
    let read = serde_json::from_str::<Value>(text).or_else(|_| serde_json::from_str(first)).unwrap_or_default();
    let of = if let Value::Array(all) = &read { all.first().cloned().unwrap_or_default() } else { read };
    of.as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default()
}

/// Whether `text` is a document of `reader`'s own, and not one it takes for an empty one.
fn own(reader: &Reader, text: &str) -> bool {
    let Ok(Some(Ok(written))) = panic::catch_unwind(AssertUnwindSafe(|| (reader.again)(text))) else { return false };
    if !text.starts_with(['{', '[']) {
        return written.lines().count() > 1 && !text.starts_with(' ') && written.lines().next() == text.lines().next();
    }
    let (kept, given) = (names(&written), names(text));
    let known = kept.intersection(&given).count();
    known > 0 && (known * 2 >= given.len() && known * 2 >= kept.len() || known > 1 && known == given.len())
}

fn good(reader: &Reader) -> Vec<String> {
    let all: BTreeSet<String> = reader.lanes.iter().flat_map(|lane| documents(lane)).collect();
    let samples = reader.samples.iter().map(|text| (*text).to_string());
    samples.chain(all.into_iter().filter(|text| own(reader, text))).collect()
}

/// Every value of the document `text` but null, wherever it stands, without the space round it; none where it is no JSON.
fn values(text: &str) -> Option<Vec<String>> {
    fn of(value: &Value, all: &mut Vec<String>) {
        match value {
            Value::Null => {}
            Value::String(text) => all.push(text.trim_ascii().to_string()),
            Value::Array(items) => items.iter().for_each(|item| of(item, all)),
            Value::Object(fields) => fields.values().for_each(|field| of(field, all)),
            other => all.push(other.to_string()),
        }
    }
    let mut all = Vec::new();
    of(&serde_json::from_str(text).ok()?, &mut all);
    all.sort_unstable();
    Some(all)
}

/// Whether what `reader` read as another thing stays as it is from then on, and it is one of [`SETTLES`]: nothing that `first` held is
/// gone, or it holds what comes of `text` with every bare word in it within marks from the beginning.
fn settled(reader: &Reader, text: &str, first: &str, second: &str) -> bool {
    let marked = || json::write(&json::parse(text).ok()?).ok().and_then(|text| (reader.again)(&text));
    SETTLES.iter().any(|(file, _)| reader.name.starts_with(file))
        && matches!((reader.again)(second), Some(Ok(third)) if third == second)
        && (values(first) == values(second) || matches!(marked(), Some(Ok(own)) if values(&own) == values(second)))
}

/// A reader that puts its words another way once is let by where it is one of [`SETTLES`], and only as long as it loses nothing.
#[test]
fn what_settles_loses_nothing() {
    let once = |name: &'static str, again: fn(&str) -> Option<Result<String, String>>| Reader {
        name,
        lanes: &[],
        samples: &[],
        keeps: &[],
        again,
    };
    // Of `{"z"…}`, with its bare word or within marks, each makes a first form; of that a second.
    let turned: fn(&str) -> Option<Result<String, String>> = |text| {
        let first = text.contains('z');
        Some(Ok(if first { r#"{"b":[2],"a":"x ","c":null}"# } else { r#"{"a":"x","b":[2]}"# }.into()))
    };
    let loses: fn(&str) -> Option<Result<String, String>> =
        |text| Some(Ok(if text.contains('z') { r#"{"a":"x","b":[2]}"# } else { r#"{"a":"x","b":[]}"# }.into()));
    let turns: fn(&str) -> Option<Result<String, String>> = |text| {
        let other = text.starts_with(r#"{"b""#);
        Some(Ok(if other { r#"{"a":"x","b":[2]}"# } else { r#"{"b":[2],"a":"x"}"# }.into()))
    };
    // A key that nobody knows is kept with a part that does not read, and goes with one that does.
    let marked: fn(&str) -> Option<Result<String, String>> = |text| {
        let bare = text.contains(":0x");
        Some(Ok(if bare { r#"{"z":"0x","own":true}"# } else { r#"{"z":"0x"}"# }.into()))
    };
    let of = |name, again| wrong(&once(name, again), r#"{"z":0x,"own":true}"#);
    assert_eq!((of("ai/lint/rule.rs read", turned), of("ai/lint/rule.rs read", marked)), (None, None));
    assert!(of("ai/lint/rule.rs read", loses).is_some(), "a value is gone");
    assert!(of("ai/lint/rule.rs read", turns).is_some(), "it never stands");
    assert!(of("another.rs read", turned).is_some(), "another reader");
}

/// What is wrong with how `reader` took `text` and its own words after it.
fn wrong(reader: &Reader, text: &str) -> Option<String> {
    WHERE.with(|at| *at.borrow_mut() = None);
    let ended = panic::catch_unwind(AssertUnwindSafe(|| {
        let first = match (reader.again)(text)? {
            Ok(first) => first,
            Err(why) => return Some(format!("CANNOT BE WRITTEN\n    {why}")),
        };
        match (reader.again)(&first) {
            Some(Ok(second)) if second == first || settled(reader, text, &first, &second) => None,
            Some(Ok(second)) => {
                let at = first.bytes().zip(second.bytes()).take_while(|(a, b)| a == b).count();
                let near = |s: &str| {
                    String::from_utf8_lossy(&s.as_bytes()[at.saturating_sub(60)..(at + 60).min(s.len())]).into_owned()
                };
                Some(format!("READS AS ANOTHER\n    {:?}\n    {:?}", near(&first), near(&second)))
            }
            Some(Err(why)) => Some(format!("CANNOT BE WRITTEN AGAIN\n    {why}")),
            None => Some("DOES NOT READ ITS OWN".to_string()),
        }
    }));
    ended.unwrap_or_else(|_| Some(format!("PANIC {}", WHERE.with(|at| at.borrow_mut().take()).unwrap_or_default())))
}

fn asked(reader: &Reader, good: &[String], seed: u64, cases: usize) -> Found {
    let mut dice = Dice(reader.name.bytes().fold(seed, |a, b| a.wrapping_mul(31).wrapping_add(u64::from(b))));
    let mut found = Found::new();
    let mut say = |text: &str, how: String| {
        let Some(what) = wrong(reader, text) else { return };
        let kind = what.lines().next().unwrap_or_default().to_string();
        let known = |(file, of, within, _): &(&str, &str, &str, &str)| {
            reader.name.starts_with(file) && kind == *of && text.contains(within)
        };
        if KNOWN.iter().any(known) {
            return;
        }
        let of = found.entry(format!("{} {kind}", reader.name)).or_insert((0, format!("{how}\n    {what}")));
        of.0 += 1;
    };
    for (i, text) in good.iter().enumerate() {
        say(text, format!("sample {i} as it is"));
    }
    for n in 0..if good.is_empty() { 0 } else { cases } {
        let (text, other) = (dice.pick(good).clone(), dice.pick(good).clone());
        let text = hurt::bad(&mut dice, &text, &other);
        say(&text, format!("seed {seed} n {n} {:?}", text.chars().take(300).collect::<String>()));
    }
    found
}

const LATER: &str = "laterByFar";

/// The places of the objects in `v`, and what each is called whatever it is the how-manieth of.
fn places(v: &Value, at: &str, kind: &str, out: &mut BTreeMap<String, String>) {
    match v {
        Value::Object(all) => {
            out.entry(kind.to_string()).or_insert_with(|| at.to_string());
            for (k, v) in all {
                let step = k.replace('~', "~0").replace('/', "~1");
                places(v, &format!("{at}/{step}"), &format!("{kind}/{k}"), out);
            }
        }
        Value::Array(all) => {
            all.iter().enumerate().for_each(|(i, v)| places(v, &format!("{at}/{i}"), &format!("{kind}/*"), out));
        }
        _ => {}
    }
}

/// The topmost places of `good` in which `reader` keeps a field it does not know.
fn keeps(reader: &Reader, good: &[String]) -> BTreeSet<String> {
    let later = serde_json::json!({ "a": [1.5, "\u{e9}", null], "b": {} });
    let mut kept = BTreeSet::new();
    for text in good.iter().take(40) {
        let Ok(whole) = serde_json::from_str::<Value>(text) else { continue };
        let mut of = BTreeMap::new();
        places(&whole, "", "", &mut of);
        for (kind, at) in of {
            if kept.iter().any(|top: &String| kind == *top || kind.starts_with(&format!("{top}/"))) {
                continue;
            }
            let mut newer = whole.clone();
            newer
                .pointer_mut(&at)
                .and_then(Value::as_object_mut)
                .expect("an object")
                .insert(LATER.into(), later.clone());
            let Some(Ok(written)) = (reader.again)(&newer.to_string()) else { continue };
            let read = serde_json::from_str::<Value>(&written).expect("its own JSON");
            if read.pointer(&format!("{at}/{LATER}")) == Some(&later) {
                kept.insert(kind);
            }
        }
    }
    kept
}

/// What is read and written again is the same thing when it is read, and a field nobody knows is kept where it always was.
#[test]
fn what_is_read_and_written_reads_as_the_same() {
    let _alone = watch();
    // One that writes another thing each time, and one that ends, are both found.
    let grows = Reader { name: "a b", lanes: &[], samples: &[], keeps: &[], again: |t| Some(Ok(format!("{t}+"))) };
    let ends = Reader { again: |_| panic!("made to end"), ..grows };
    assert!(wrong(&grows, "a").is_some_and(|what| what.starts_with("READS AS ANOTHER")));
    assert!(wrong(&ends, "a").is_some_and(|what| what.starts_with("PANIC")));
    let mut found = Found::new();
    let mut wrong = String::new();
    for reader in READERS {
        let good = good(reader);
        if good.is_empty() {
            wrong += &format!("{} is given no sample of its own by {:?}\n", reader.name, reader.lanes);
        }
        found.extend(asked(reader, &good, hurt::seed(), hurt::cases(60)));
        let kept = keeps(reader, &good);
        if !kept.iter().map(String::as_str).eq(reader.keeps.iter().copied()) {
            wrong += &format!("{} keeps what it does not know in {kept:?}, not in {:?}\n", reader.name, reader.keeps);
        }
    }
    // The words of a panic are cut short.
    print!("{}{wrong}", told(&found));
    assert!(found.is_empty() && wrong.is_empty(), "what is said above");
}

/// The first parameter's type and the name of each public function of `text`.
fn functions(text: &str) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    for (at, _) in text.match_indices("pub fn ") {
        let of = &text[at + 7..];
        let of = &of[..of.find('{').unwrap_or(of.len())];
        let Some((name, rest)) = of.split_once('(') else { continue };
        let (given, back) = rest.rsplit_once("->").unwrap_or((rest, ""));
        let first = given.split_once(':').map_or("", |(_, kind)| kind);
        out.push((name.to_string(), kotlin::trim(first).to_string(), kotlin::trim(back).to_string()));
    }
    out
}

/// Whether a file's public functions read a text and write one.
fn pairs(text: &str) -> bool {
    let all = functions(text);
    let begins = |name: &str, with: &[&str]| with.iter().any(|w| name == *w || name.starts_with(&format!("{w}_")));
    let reads = all.iter().any(|(name, given, _)| {
        let text = ["Option<&str>", "&str", "&[u8]"].iter().any(|kind| given.starts_with(kind));
        text && begins(name, &["read", "decode", "parse"])
    });
    let writes = all.iter().any(|(name, _, back)| {
        let text = ["String", "Result<String", "Option<String"].iter().any(|kind| back.starts_with(kind));
        text && begins(name, &["write", "encode", "text", "line"])
    });
    reads && writes
}

fn files(at: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(at).expect("a folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// A reader that is new, with a writer beside it, joins the table or says why it does not.
#[test]
fn every_reader_that_writes_is_here() {
    assert!(pairs("pub fn read(text: &str) -> X {}\npub fn write(x: &X) -> String {}"));
    assert!(!pairs("pub fn read(text: &str) -> X {}"));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../neue-core/src");
    let mut all = Vec::new();
    files(&root, &mut all);
    let name = |path: &Path| path.strip_prefix(&root).expect("within").to_string_lossy().replace('\\', "/");
    let found: BTreeSet<String> = all
        .iter()
        .filter(|path| pairs(&std::fs::read_to_string(path).expect("a source")))
        .map(|path| name(path))
        .collect();
    let named: BTreeSet<String> =
        READERS.iter().filter_map(|r| r.name.split_once(' ')).map(|(file, _)| file.to_string()).collect();
    let no_pair: BTreeSet<String> = NO_PAIR.iter().map(|(file, _)| (*file).to_string()).collect();
    let new: Vec<_> = found.iter().filter(|f| !named.contains(*f) && !no_pair.contains(*f)).collect();
    assert!(
        new.is_empty(),
        "each reads a text and writes one: give it a line in READERS, or in NO_PAIR with why not: {new:#?}"
    );
    let gone: Vec<_> = named.iter().chain(&no_pair).filter(|f| !root.join(f).exists()).collect();
    assert!(gone.is_empty(), "no such file: {gone:?}");
}

/// Where a document's text that failed may be nothing: each file, and why nothing is lost by it.
const EMPTY_TEXTS: &[(&str, &str)] = &[
    ("neue-ai/src/remote/remote_door.rs", "what a phone is shown, made anew at each look"),
    ("neue-core/src/ai/brain/brain_checks.rs", "whole numbers, words and switches: it cannot fail"),
    ("neue-core/src/ai/brain/sleep/sleep.rs", "two entries compared, and nothing written"),
    ("neue-core/src/ai/code/code_package.rs", "the manifest alone: words and whole numbers"),
    ("neue-core/src/ai/code/code_reading.rs", "whole numbers, words and switches: it cannot fail"),
    (
        "neue-core/src/ai/crew/crew_clearing.rs",
        "when old crews were looked for and since when each is counted: whole numbers and words",
    ),
    ("neue-core/src/ai/feedback/mod.rs", "whole numbers, words and switches: it cannot fail"),
    ("neue-core/src/ai/lint/rule.rs", "two rules compared, and nothing written"),
    ("neue-core/src/ai/goal/asked.rs", "words by their names alone: it cannot fail"),
    ("neue-core/src/ai/goal/manager.rs", "whole numbers, words and switches: it cannot fail"),
    ("neue-core/src/ai/questions/tray.rs", "whole numbers, words and switches: it cannot fail"),
    ("neue-core/src/ai/report/book/guide_card_links.rs", "whole numbers, words and switches: it cannot fail"),
    ("neue-core/src/crash/crash_entry.rs", "whole numbers, words and switches: it cannot fail"),
    ("neue-core/src/crash/crash_status.rs", "whole numbers, words and switches: it cannot fail"),
    ("neue-core/src/duel/net/net_match.rs", "whole numbers, words and switches: it cannot fail"),
    ("neue-core/src/duel/record/duel_results.rs", "whole numbers, words and switches: it cannot fail"),
    ("neue-core/src/duel/search/ladder/ladder.rs", "whole numbers, words and switches: it cannot fail"),
    ("neue-core/src/operator/operator_digest.rs", "whole numbers, words and switches: it cannot fail"),
    ("neue-core/src/operator/operator_inbox.rs", "whole numbers, words and switches: it cannot fail"),
    ("neue-core/src/operator/operator_lock.rs", "whole numbers, words and switches: it cannot fail"),
    ("neue-core/src/operator/operator_log.rs", "whole numbers, words and switches: it cannot fail"),
    ("neue-core/src/operator/operator_requests.rs", "whole numbers, words and switches: it cannot fail"),
    ("neue-core/src/operator/run_hours.rs", "whole numbers, words and switches: it cannot fail"),
    ("neue-core/src/shootout/store/shootout_log.rs", "two answers compared, and nothing written"),
    ("neue-operator/src/window.rs", "what is read to Claude, and nothing written"),
    ("neue-pages/src/mapper/puzzles.rs", "a solved line to play, in memory"),
    ("neue-pages/src/pages/duel/reviews.rs", "a record handed to the review, in memory"),
    ("neue-pages/src/pages/duel/search_seat.rs", "the table handed to a search, in memory"),
    ("neue-pages/src/pages/duel/solve.rs", "the table handed to a search, in memory"),
    ("neue-pages/src/present/module_data.rs", "a code of a deck, of whole numbers"),
    ("neue-pages/src/reader/exports.rs", "the names its pictures are looked up by, and nothing written"),
    ("neue-pages/src/sync/centre.rs", "compared with what stood before, and nothing written"),
    ("neue-pages/src/tools/duel.rs", "the table handed to a search, in memory"),
    ("neue-pages/src/tray/writes.rs", "words and whole numbers, for a write's print: it cannot fail"),
];

/// A text that could not be written is never written as nothing in its place (B1098): whoever makes a document's text says that it
/// failed. The files that do not say are named, each with why they need not.
#[test]
fn no_text_that_failed_is_taken_for_an_empty_one() {
    fn empties(text: &str) -> bool {
        text.match_indices(".unwrap_or_default()").any(|(at, _)| {
            let before = &text[..at];
            let from = before.rfind([';', '{', '}']).map_or(0, |from| from + 1);
            ["encode(", "::write(", "encode_pretty("].iter().any(|made| before[from..].contains(made))
        })
    }
    assert!(empties("fn a() { x::encode(\n  self).unwrap_or_default() }"));
    assert!(!empties("fn a() { x::encode(self)?; b.unwrap_or_default() }"));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut found = BTreeSet::new();
    for of in
        ["neue-core", "neue-pages", "neue-ai", "neue-runs", "neue-operator", "neue-host", "neue-store", "neue-app"]
    {
        let mut all = Vec::new();
        files(&root.join(of).join("src"), &mut all);
        for path in all {
            if empties(&std::fs::read_to_string(&path).expect("a source")) {
                found.insert(path.strip_prefix(&root).expect("within").to_string_lossy().replace('\\', "/"));
            }
        }
    }
    let named: BTreeSet<String> = EMPTY_TEXTS.iter().map(|(file, _)| (*file).to_string()).collect();
    assert_eq!(found, named, "say that it failed, or name the file with why nothing is lost");
}

/// The long one, as many shakes of every reader as `NEUE_HURT_CASES` says (`main.rs` has the command).
#[test]
#[ignore = "it is long: CI runs it, and whoever has the time"]
fn again_for_long() {
    let _alone = watch();
    let mut found = Found::new();
    for reader in READERS {
        found.extend(asked(reader, &good(reader), hurt::seed(), hurt::cases(2_000)));
    }
    print!("{}", told(&found));
    assert!(found.is_empty(), "what is said above");
}

/// For who writes a new line of the table: which lanes hold samples of each reader's own, and what it keeps.
#[test]
#[ignore = "by hand: it says what to write in the table"]
fn which_lanes() {
    let _alone = watch();
    let dir = committed_dir();
    let manifest = read_manifest(&dir).expect("the fixtures' list");
    let all: Vec<(&String, BTreeSet<String>)> = manifest.lanes.keys().map(|lane| (lane, documents(lane))).collect();
    for reader in READERS {
        let of = |docs: &BTreeSet<String>| docs.iter().filter(|text| own(reader, text)).cloned().collect::<Vec<_>>();
        let mut lanes: Vec<(usize, &String, BTreeSet<String>)> = all
            .iter()
            .map(|(lane, docs)| {
                let own = of(docs);
                (own.len(), *lane, keeps(reader, &own))
            })
            .filter(|l| l.0 > 0)
            .collect();
        lanes.sort_by_key(|l| std::cmp::Reverse(l.0));
        lanes.truncate(5);
        println!("LANES\t{}\t{}", reader.name, serde_json::json!(lanes));
    }
}
