//! R7.7a's lanes, what Present makes and what Ai does in it, in the shapes `ParityPresentMade.kt` wrote Kotlin's answers:
//! `present-modules`, `present-writer` and `present-report`.

use neue_core::duel::rules::DuelRandom;
use neue_core::json::{self, Object};
use neue_core::kotlin;
use neue_core::kotlinx::{self, Map};
use neue_core::present::ai::present_brief::{self, PresentBrief};
use neue_core::present::ai::present_report;
use neue_core::present::ai::present_writer::{self, Context, Refusal};
use neue_core::present::ai::restyle_brief::{self, RestyleBrief};
use neue_core::present::modules::{self, ModuleInput, Refreshed};
use neue_core::present::present_codec::JSON;
use neue_core::present::present_model::{Element, ModuleRef, Para, Presentation, RunStyle, Slide};
use neue_core::present::stage::webcam_layout::WebcamZone;
use serde_json::{Value, json};

use crate::present::{answered, doc, docs, every, list, read, text, texts, written};

fn written_all(slides: &[Slide]) -> Vec<String> {
    slides.iter().map(doc).collect()
}

// ---- present-modules -------------------------------------------------------------------------------------------------

fn kept_as(text: &str) -> ModuleRef {
    ModuleRef { params: Map(vec![("input".to_string(), text.to_string())]), ..ModuleRef::new("SIDING") }
}

fn refreshed(input: &Value) -> Value {
    let old: Slide = read(text(input, "old"));
    let made: Vec<Slide> = docs(input, "made");
    let unlinked = |s: &Slide| {
        let mut s = s.clone();
        if let Some(module) = &mut s.module {
            module.params.0.retain(|(key, _)| key != modules::PARAM_MATCHUP);
        }
        s
    };
    let of = |made: &[Slide]| match modules::refreshed(&old, made) {
        Refreshed::Made(slide) => format!("made {}", doc(&*slide)),
        Refreshed::Gone(why) => format!("gone {why}"),
    };
    json!({
        "matchup": modules::matchup_of(&old),
        "today's": of(&made),
        "nothing": of(&[]),
        "unlinked": of(&made.iter().map(unlinked).collect::<Vec<_>>()),
    })
}

/// `present-modules`: the slides each makes, one made again, and the matchup a siding slide is about.
pub fn present_modules(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => json!(vec![
            modules::SIDING.to_string(),
            modules::MATCHUPS.to_string(),
            modules::PERFORMERS.to_string(),
            modules::TOURNAMENT.to_string(),
            modules::SHOUTOUTS.to_string(),
            modules::ODDS.to_string(),
            modules::RATIOS.to_string(),
            modules::GET_THE_DECK.to_string(),
            modules::TECH.to_string(),
            modules::COMBO.to_string(),
            modules::DECKLIST.to_string(),
            modules::PARAM_MATCHUP.to_string(),
            modules::ALL.join(", "),
        ]),
        "words" => {
            let words = texts(input, "words");
            json!({
                "name": words.iter().map(|w| modules::name(w)).collect::<Vec<_>>(),
                "line": words.iter().map(|w| modules::line(w)).collect::<Vec<_>>(),
                "manual": words.iter().map(|w| modules::manual(w).to_string()).collect::<Vec<_>>(),
            })
        }
        "missing" => {
            let from: ModuleInput = read(text(input, "input"));
            json!(texts(input, "words").into_iter().map(|w| modules::missing(w, &from)).collect::<Vec<_>>())
        }
        "generate" => {
            let from: ModuleInput = read(text(input, "input"));
            let made = modules::generate(text(input, "type"), &from, 99, &mut DuelRandom::for_entry(11, 0));
            json!(written_all(&made.expect("numbers that are finite")))
        }
        "notFinite" => {
            let made = |expected: f64| {
                let from = ModuleInput { expected: Some(expected), ..ModuleInput::new() };
                let made = modules::generate(modules::MATCHUPS, &from, 0, &mut DuelRandom::for_entry(11, 0));
                answered(made.map(|slides| json!(slides.len())))
            };
            json!([made(f64::NAN), made(f64::INFINITY)])
        }
        "inputs" => {
            let kept = list(input, "kept").iter().map(|t| t.as_str().map(kept_as));
            let all = kept.chain([None, Some(ModuleRef::new("SIDING"))]);
            json!(all.map(|module| doc(&modules::input_of(module.as_ref()))).collect::<Vec<_>>())
        }
        "refresh" => json!(doc(&modules::refresh(&read(text(input, "old")), &read(text(input, "fresh"))))),
        "refreshed" => refreshed(input),
        "defaults" => json!(every(&read::<ModuleInput>(text(input, "input")))),
        other => panic!("no op {other:?}"),
    }
}

// ---- present-writer --------------------------------------------------------------------------------------------------

/// `ParityPresentMade.cardOf`.
fn card_of(name: &str) -> Option<i32> {
    let n = kotlin::to_int_or_null(name.strip_prefix("Lantern ")?)?;
    (1..=60).contains(&n).then_some(900_000_000 + n)
}

fn objects(written: &str) -> Vec<Object> {
    let json::Element::Array(items) = json::parse_strict(written).expect("JSON") else { panic!("a list: {written}") };
    items.iter().map(|o| o.as_object().expect("an object").clone()).collect()
}

fn one_object(written: &str) -> Object {
    objects(&format!("[{written}]")).remove(0)
}

fn refused(refusal: Refusal) -> Value {
    match refusal {
        Refusal::Problem(why) => panic!("refused: {why}"),
        Refusal::Thrown(thrown) => answered(Err(thrown)),
    }
}

/// `present-writer`: Ai's operations, made, refused, and in batches.
pub fn present_writer(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => json!(present_writer::ACTIONS),
        "write" => {
            let p: Presentation = read(text(input, "doc"));
            let mut random = DuelRandom::for_entry(14, 0);
            let mut ctx = Context { card: &card_of, random: &mut random };
            let written = present_writer::apply(&p, &objects(text(input, "ops")), &mut ctx).and_then(|r| {
                // A size that is no number is taken, and what holds it can no longer be written.
                let unchanged = r.presentation == p;
                let now = if unchanged { "unchanged".to_string() } else { kotlinx::encode(&r.presentation, &JSON)? };
                Ok(json!({ "doc": now, "lines": r.lines, "ok": r.ok, "touched": r.touched }))
            });
            answered(written)
        }
        "styles" => json!(texts(input, "words").into_iter().map(present_writer::style_of).collect::<Vec<_>>()),
        "webcam" => {
            let zone = |asked: &str| match present_writer::webcam_of(WebcamZone::new(), &one_object(asked)) {
                Ok(zone) => doc(&zone),
                Err(Refusal::Problem(why)) => format!("refused: {why}"),
                Err(Refusal::Thrown(thrown)) => panic!("{}", thrown.name()),
            };
            json!(texts(input, "asked").into_iter().map(zone).collect::<Vec<_>>())
        }
        "unwritten" => {
            let style = RunStyle { size: Some(f32::NAN), ..RunStyle::new() };
            let e = Element { paras: vec![Para::of("w", style, Para::ALIGN_LEFT)], ..Element::new("e", "TEXT") };
            let mut random = DuelRandom::for_entry(1, 1);
            let mut ctx = Context { card: &card_of, random: &mut random };
            present_writer::element_of(&Object::default(), Some(&e), &mut ctx, None)
                .map_or_else(refused, |e| answered(Ok(json!(e.id))))
        }
        "stageless" => {
            let e: Element = read(text(input, "element"));
            let patched = |patch: &str| {
                let mut random = DuelRandom::for_entry(1, 1);
                let mut ctx = Context { card: &card_of, random: &mut random };
                present_writer::element_of(&one_object(patch), Some(&e), &mut ctx, None)
                    .map_or_else(refused, |e| json!(doc(&e)))
            };
            json!(texts(input, "patches").into_iter().map(patched).collect::<Vec<_>>())
        }
        other => panic!("no op {other:?}"),
    }
}

// ---- present-report --------------------------------------------------------------------------------------------------

/// The report's cards: forty lanterns, and no name for any other.
fn name_of(id: i32) -> Option<String> {
    let n = id - 900_000_000;
    (1..=40).contains(&n).then(|| format!("Lantern {n}"))
}

fn briefs() -> Vec<PresentBrief> {
    let words = |xs: &[&str]| xs.iter().map(ToString::to_string).collect::<Vec<_>>();
    vec![
        PresentBrief::default(),
        PresentBrief {
            presentation_id: Some("p1".to_string()),
            length: present_brief::SHORT.to_string(),
            tone: present_brief::TONE_HYPE.to_string(),
            modules: words(&[modules::SIDING, modules::ODDS, "LATER"]),
            script: false,
            extra: " Make it quick \n".to_string(),
            ..PresentBrief::default()
        },
        PresentBrief {
            deck_id: Some("d1".to_string()),
            deck_name: "Parade".to_string(),
            style: Presentation::STYLE_BUILD_UP.to_string(),
            length: present_brief::DEEP.to_string(),
            tone: present_brief::TONE_CALM.to_string(),
            extra: " ".to_string(),
            ..PresentBrief::default()
        },
        PresentBrief {
            deck_name: " ".to_string(),
            style: Presentation::STYLE_SLIDES.to_string(),
            length: "LATER".to_string(),
            tone: "LATER".to_string(),
            ..PresentBrief::default()
        },
    ]
}

fn restyles() -> Vec<RestyleBrief> {
    let brief = |ask: &str, slide: Option<&str>, slide_number: i32, readable: bool, picture: bool| RestyleBrief {
        presentation_id: "p1".to_string(),
        ask: ask.to_string(),
        slide_id: slide.map(String::from),
        slide_number,
        readable,
        picture,
    };
    vec![
        brief(" Neon, loud ", None, 0, true, false),
        brief(" ", Some("s4"), 4, false, true),
        brief("x", Some("s4"), 4, true, false),
        brief("x", None, 4, false, true),
    ]
}

/// `present-report`: a presentation in words, what is wrong with a slide, and what the two launchers ask.
pub fn present_report(input: &Value) -> Value {
    let shown = || {
        let p: Presentation = read(text(input, "doc"));
        let last = i32::try_from(p.slides.len()).expect("few slides");
        (p, -1..=last)
    };
    match text(input, "op") {
        "constants" => json!(vec![
            present_report::WORDS.to_string(),
            written(present_report::SMALLEST),
            kotlin::double_to_string(present_report::CONTRAST),
            present_brief::SHORT.to_string(),
            present_brief::STANDARD.to_string(),
            present_brief::DEEP.to_string(),
            present_brief::LENGTHS.join(", "),
            present_brief::TONE_TEACHING.to_string(),
            present_brief::TONE_HYPE.to_string(),
            present_brief::TONE_CALM.to_string(),
            present_brief::TONES.join(", "),
            present_brief::OFFERED.join(", "),
            restyle_brief::SUGGESTIONS.join(", "),
        ]),
        "outline" => json!(present_report::outline(&shown().0, &name_of)),
        "pages" => {
            let p = shown().0;
            let page = |asked: &str| {
                let (start, count) = asked.split_once(' ').expect("two numbers");
                let int = |n: &str| kotlin::to_int_or_null(n).expect("an Int");
                present_report::outline_of(&p, &name_of, int(start), int(count))
            };
            json!(texts(input, "pages").into_iter().map(page).collect::<Vec<_>>())
        }
        "check" => {
            let (p, all) = shown();
            json!(all.map(|i| present_report::check(&p, i)).collect::<Vec<_>>())
        }
        "deckWords" => {
            let (p, all) = shown();
            json!(all.map(|i| present_report::deck_words(&p, i, &name_of)).collect::<Vec<_>>())
        }
        "briefs" => {
            let slides = |b: &PresentBrief| format!("{}..{}", b.slides().start(), b.slides().end());
            json!(briefs().iter().map(PresentBrief::message).chain(briefs().iter().map(slides)).collect::<Vec<_>>())
        }
        "lengths" => {
            let words = |w: &str| {
                let m = present_brief::minutes(w);
                let (name, line, tone) =
                    (present_brief::length_name(w), present_brief::length_line(w), present_brief::tone_name(w));
                format!("{}..{} {name} {line} {tone}", m.start(), m.end())
            };
            json!(texts(input, "words").into_iter().map(words).collect::<Vec<_>>())
        }
        "restyles" => json!(restyles().iter().map(RestyleBrief::message).collect::<Vec<_>>()),
        other => panic!("no op {other:?}"),
    }
}
