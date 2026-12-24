//! R7.7c's lanes, deck profiles made from a guide, in the shapes `ParityProfiles.kt` wrote Kotlin's answers:
//! `profile-plan`, `profile-slides`, `profile-guide` and `profile-review`.
//!
//! A fresh id is random in Kotlin, so each side answers it as its letter and its place, once its shape is checked.

use neue_core::ai::report::book::guide_book::{self, GuideBook};
use neue_core::duel::rules::DuelRandom;
use neue_core::kotlin::{self, random::Random};
use neue_core::kotlinx::{self, Config, Map};
use neue_core::model::card::{Card, CardId};
use neue_core::present::guide_profile::{self, Asked, Unmade};
use neue_core::present::present_model::{DeckFocus, DeckSnapshot, Element, Presentation, Slide};
use neue_core::present::profile_examples::{CannonsExample, PriorCannons};
use neue_core::present::profile_plan::{self, ProfileInputs, ProfilePage, ProfilePlan, Unread};
use neue_core::present::speaker_cues::SpeakerCues;
use neue_core::present::stage::webcam_layout::WebcamZone;
use neue_core::present::{editorial_slides, picture_detail, profile_brief, profile_reasons, profile_review};
use serde_json::{Value, json};

use crate::learn::{asked, digested, field, flag, int_of, items, list, maybe, text, text_map, texts};
use crate::present::{doc, read};

// ---- what the lanes share --------------------------------------------------------------------------------------------

/// `ParityProfiles.Source`: a deck, a guide and the cards a device has.
struct Source {
    deck: DeckSnapshot,
    guide: Option<GuideBook>,
    cards: Vec<Card>,
}

fn source(said: &Value) -> Source {
    let card = |c: &Value| {
        let c = items(c);
        let word = |i: usize| c[i].as_str().expect("words").to_string();
        Card {
            id: CardId(int_of(&c[0])),
            name: word(1),
            type_name: word(2),
            frame_type: word(3),
            level: (!c[4].is_null()).then(|| int_of(&c[4])),
            description: word(5),
            ..Card::default()
        }
    };
    let guide = maybe(said, "guide").map(|t| guide_book::read(Some(t)).expect("a guide"));
    Source { deck: read(text(said, "deck")), guide, cards: list(said, "cards").iter().map(card).collect() }
}

fn within<T>(source: &Source, answer: impl FnOnce(&ProfileInputs<'_>) -> T) -> T {
    let card = |id: i32| source.cards.iter().find(|c| c.id.0 == id);
    answer(&ProfileInputs::new(source.deck.clone(), source.guide.as_ref(), &card).expect("a guide that writes"))
}

fn random() -> Random {
    DuelRandom::for_entry(17, 0)
}

/// `ParityProfiles.outcome`, of what refuses in words.
fn outcome<T: Into<Value>>(of: Result<T, String>) -> Value {
    match of {
        Ok(value) => json!({ "ok": value.into() }),
        Err(why) => json!({ "refused": why }),
    }
}

fn strict<T: kotlinx::Typed>(written: &str) -> T {
    kotlinx::decode(written, &Config::DEFAULT).unwrap_or_else(|why| panic!("{why}: {written}"))
}

fn images(input: &Value) -> Map<String, String> {
    Map(text_map(field(input, "images")))
}

/// Every fresh id by its letter and its place among that letter's.
#[derive(Default)]
struct Fresh(Vec<(String, String)>);

impl Fresh {
    fn held(&self, id: &str) -> Option<String> {
        self.0.iter().find(|(was, _)| was == id).map(|(_, now)| now.clone())
    }

    fn give(&mut self, id: &str) -> String {
        let (letter, rest) = id.split_at(1);
        let known = rest.len() == 8 && rest.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
        assert!("seag".contains(letter) && known && self.held(id).is_none(), "not a fresh id: {id}");
        let n = self.0.iter().filter(|(was, _)| was.starts_with(letter)).count() + 1;
        self.0.push((id.to_string(), format!("{letter}{n}")));
        format!("{letter}{n}")
    }

    fn slide(&mut self, s: &Slide) -> Slide {
        let mut s = s.clone();
        s.id = self.give(&s.id);
        for e in &mut s.elements {
            e.id = self.give(&e.id);
            e.group = e.group.take().map(|g| self.held(&g).unwrap_or_else(|| self.give(&g)));
            for a in &mut e.animations {
                a.id = self.give(&a.id);
            }
        }
        s
    }
}

fn tidy_slide(s: &Slide) -> Slide {
    Fresh::default().slide(s)
}

fn tidy(p: &Presentation) -> Presentation {
    let mut fresh = Fresh::default();
    Presentation { slides: p.slides.iter().map(|s| fresh.slide(s)).collect(), ..p.clone() }
}

// ---- profile-plan ----------------------------------------------------------------------------------------------------

fn plan_read(written: &str) -> Value {
    match ProfilePlan::read(written) {
        Ok(plan) => json!({ "ok": {
            "written": plan.write().expect("numbers that are finite"),
            "evidence": outcome(plan.require_evidence().map(|()| true)),
        } }),
        Err(Unread::Json(_)) => json!({ "unread": true }),
        Err(Unread::Refused(why)) => json!({ "refused": why }),
    }
}

/// `profile-plan`: outlines read, refused and compiled.
pub fn profile_plan(input: &Value) -> Value {
    asked(input, |input| match text(input, "op") {
        "constants" => json!([
            profile_plan::FORMAT,
            profile_plan::OFF,
            profile_plan::ZONES.join(", "),
            editorial_slides::LAYOUTS.join(", ")
        ]),
        "zones" => json!(texts(input, "words").iter().map(|w| profile_plan::zone_name(w)).collect::<Vec<_>>()),
        "keys" => json!(texts(input, "words").iter().map(|w| profile_plan::image_key(w)).collect::<Vec<_>>()),
        "addresses" => {
            let of = |address: &String| {
                let page = ProfilePage { title: "t".to_string(), address: address.clone(), ..ProfilePage::new("link") };
                let nothing = Source { deck: DeckSnapshot::new(), guide: None, cards: Vec::new() };
                outcome(within(&nothing, |data| data.check_page(&page).map(|()| true)))
            };
            json!(texts(input, "words").iter().map(of).collect::<Vec<_>>())
        }
        "read" => plan_read(text(input, "text")),
        "values" => {
            let file = text(input, "file");
            json!(texts(input, "values").iter().map(|v| plan_read(&file.replace("<>", v))).collect::<Vec<_>>())
        }
        "compile" => {
            let plan: ProfilePlan = strict(text(input, "plan"));
            let made = within(&source(field(input, "source")), |data| {
                data.compile(&plan, "p1", 12, &images(input), &mut random())
            });
            outcome(made.map(|p| doc(&tidy(&p))))
        }
        other => panic!("no op {other:?}"),
    })
}

// ---- profile-slides --------------------------------------------------------------------------------------------------

fn list_text(ids: &[i32]) -> String {
    format!("[{}]", ids.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "))
}

fn or_null<T: ToString>(of: Option<T>) -> String {
    of.map_or("null".to_string(), |v| v.to_string())
}

fn payments(data: &ProfileInputs<'_>, prior: Option<&PriorCannons>, focus: Option<i32>) -> Vec<String> {
    let mut out = Vec::new();
    for n in (0..=30).chain(99..=102) {
        for t in 0..=14 {
            if let Some(e) = data.example(n, t, prior, focus) {
                let CannonsExample { pair, rank, fusion, level, spare, return_rank } = e;
                let (pair, spare) = (list_text(&pair), or_null(spare));
                out.push(format!("{n} {t}: {pair} {rank} {fusion} {level} {spare} {return_rank}"));
            }
        }
    }
    out
}

fn crop_of(said: &Value) -> Vec<f32> {
    let number = |v: &Value| kotlin::to_float_or_null(v.as_str().expect("a number's words")).expect("a number");
    items(said).iter().map(number).collect()
}

/// `ParityProfiles.renamed`: the ids a change gave, by their letters and places; those the slide had stay.
fn renamed(mut now: Slide, was: &Slide) -> Slide {
    let mut had: Vec<String> = Vec::new();
    for e in &was.elements {
        had.push(e.id.clone());
        had.extend(e.group.clone());
        had.extend(e.animations.iter().map(|a| a.id.clone()));
    }
    let mut given: Vec<(String, String)> = Vec::new();
    let mut of = |id: &mut String| {
        if had.contains(id) {
            return;
        }
        let known = given.iter().find(|(was, _)| was == id).map(|(_, now)| now.clone());
        let name = known.unwrap_or_else(|| {
            let name = format!("new-{}{}", id.chars().next().unwrap_or(' '), given.len() + 1);
            given.push((id.clone(), name.clone()));
            name
        });
        *id = name;
    };
    for e in &mut now.elements {
        of(&mut e.id);
        if let Some(group) = &mut e.group {
            of(group);
        }
        e.animations.iter_mut().for_each(|a| of(&mut a.id));
    }
    now
}

fn close_up(input: &Value) -> Value {
    let slide: Slide = read(text(input, "slide"));
    let crops: Vec<Vec<f32>> = list(input, "crops").iter().map(crop_of).collect();
    let of = |id: &String| {
        let pair = slide.element(id).and_then(|e| picture_detail::pair(&slide, e));
        let mut out = vec![json!(pair.map(|p| format!("{} {}", p.first.id, p.last.id)))];
        for crop in &crops {
            for reveal in [true, false] {
                let made = picture_detail::reframe(&slide, id, crop, reveal, &mut random());
                out.push(outcome(made.map(|s| doc(&renamed(s, &slide)))));
            }
        }
        Value::Array(out)
    };
    Value::Array(texts(input, "picked").iter().map(of).collect())
}

/// `profile-slides`: every layout, a payment's sums, a hand's odds and a picture's close-up.
pub fn profile_slides(input: &Value) -> Value {
    let make = |input: &Value| -> Vec<Value> {
        let zone: WebcamZone = read(text(input, "camera"));
        within(&source(field(input, "source")), |data| {
            let of = |page: &String| {
                let made = data.make(&strict::<ProfilePage>(page), &zone, &images(input), &mut random());
                outcome(made.map(|s| doc(&tidy_slide(&s))))
            };
            texts(input, "pages").iter().map(of).collect()
        })
    };
    let pair = |data: &ProfileInputs<'_>, ids: &[i32], hand: i32| {
        let of = data.opening_pair(ids, hand);
        outcome(of.map(|p| format!("{} {} {} {} {}", p.first, p.second, p.hand, p.deck_size, p.percent)))
    };
    asked(input, |input| match text(input, "op") {
        "make" => Value::Array(make(input)),
        "changed" => {
            let slides = make(input);
            let of = |v: &Value| match v.get("ok").and_then(Value::as_str) {
                _ if *v == slides[0] => json!("as it was"),
                Some(slide) => digested(slide),
                None => v.clone(),
            };
            slides.iter().map(of).collect()
        }
        "payments" => {
            let prior = field(input, "prior").as_array().map(|p| PriorCannons::new(int_of(&p[0]), int_of(&p[1])));
            let focus = field(input, "focus");
            let focus = (!focus.is_null()).then(|| int_of(focus));
            json!(within(&source(field(input, "source")), |data| payments(data, prior.as_ref(), focus)))
        }
        "against" => within(&source(field(input, "source")), |data| {
            let of = |t: i32| {
                let row = |(n, e): &(i32, Option<CannonsExample>)| {
                    let pair = e.as_ref().map(|e| list_text(&e.pair));
                    format!("{n} {} {}", or_null(pair), or_null(e.as_ref().map(|e| e.fusion)))
                };
                data.counts_against(t).iter().map(row).collect::<Vec<_>>().join("; ")
            };
            json!((-1..=15).map(of).collect::<Vec<_>>())
        }),
        "pairs" => within(&source(field(input, "source")), |data| {
            let of = |hand: &Value| {
                let ids: Vec<i32> = items(&hand[0]).iter().map(int_of).collect();
                pair(data, &ids, int_of(&hand[1]))
            };
            list(input, "hands").iter().map(of).collect()
        }),
        "counted" => {
            let pile = |p: &Value| vec![int_of(&p[0]); usize::try_from(int_of(&p[1])).expect("copies")];
            let main = list(input, "piles").iter().flat_map(pile).collect();
            let deck = Source { deck: DeckSnapshot { main, ..DeckSnapshot::new() }, guide: None, cards: Vec::new() };
            within(&deck, |data| {
                let of = |hand| data.opening_pair(&[900_000_001, 900_000_002], hand).expect("a hand").percent;
                json!([of(5), of(6)])
            })
        }
        "crops" => {
            json!(list(input, "crops").iter().map(|c| picture_detail::valid(&crop_of(c))).collect::<Vec<_>>())
        }
        "closeup" => close_up(input),
        other => panic!("no op {other:?}"),
    })
}

// ---- profile-guide ---------------------------------------------------------------------------------------------------

fn unmade(why: Unmade) -> Value {
    match why {
        Unmade::Argument(why) => json!({ "refused": why }),
        Unmade::State(why) => json!({ "state": why }),
    }
}

fn found(p: &Presentation, live: Option<&ProfileInputs<'_>>, measured: bool, missing: &[String]) -> Vec<String> {
    let here = |key: &str| !missing.iter().any(|m| m == key);
    let all = profile_review::check(p, live, measured, &here);
    all.iter().map(|f| format!("{}: {}", or_null(f.slide), f.message)).collect()
}

/// What the room can read of a slide.
fn room(s: &Slide) -> String {
    let words = |e: &Element| format!("{} {}", e.plain_text(), e.qr.as_deref().unwrap_or_default());
    s.elements.iter().map(words).collect::<Vec<_>>().join("\n")
}

fn uncovered(p: &Presentation) -> Vec<String> {
    profile_review::uncovered(p).iter().map(|(zone, id)| format!("{zone} {id}")).collect()
}

/// `ParityProfiles.told`.
fn told(data: &ProfileInputs<'_>, plan: &ProfilePlan) -> Value {
    let talk = data.compile(plan, "p1", 0, &Map::default(), &mut random()).map(|talk| {
        let mut findings: Vec<String> = Vec::new();
        for f in found(&tidy(&talk), Some(data), false, &[]) {
            if !findings.contains(&f) {
                findings.push(f);
            }
        }
        findings.truncate(40);
        let words = talk.slides.iter().map(room).collect::<Vec<_>>().join("\n");
        json!({ "room": digested(&words), "uncovered": uncovered(&talk), "found": findings })
    });
    json!({ "ok": { "plan": plan.write().expect("numbers that are finite"), "talk": outcome(talk) } })
}

fn stamps(data: &ProfileInputs<'_>) -> Value {
    let mut disputed: Vec<String> = guide_profile::disputed_notes(data)
        .into_iter()
        .map(|((zone, id), note)| format!("{zone} {id} {note}"))
        .collect();
    disputed.sort_by(|a, b| kotlin::compare(a, b));
    let page = |id: &String| {
        let page = guide_profile::chapter(data, id);
        outcome(page.map(|p| kotlinx::encode(&p, &Config::DEFAULT).expect("numbers that are finite")))
    };
    let ids: Vec<String> = data.stamps.0.iter().map(|(id, _)| id.clone()).chain(["c-gone".to_string()]).collect();
    json!({
        "list": data.list_stamp,
        "chapters": data.stamps.0,
        "origin": doc(&data.origin(true)),
        "disputed": disputed,
        "pages": ids.iter().map(page).collect::<Vec<_>>(),
    })
}

/// `profile-guide`: outlines from a guide, its stamps, the brief and the speaker's sheet.
pub fn profile_guide(input: &Value) -> Value {
    let given = |input: &Value| source(field(input, "source"));
    asked(input, |input| match text(input, "op") {
        "outline" => {
            let ask = list(input, "ask");
            let chapters: Vec<String> = items(&ask[5]).iter().map(|c| c.as_str().expect("an id").to_string()).collect();
            let word = |i: usize| ask[i].as_str().expect("words");
            let asked = Asked {
                name: word(0),
                creator: word(1),
                theme: word(2),
                camera: word(3),
                individual: ask[4].as_bool().expect("yes or no"),
                chapters: &chapters,
            };
            within(&given(input), |data| {
                guide_profile::outline(data, &asked).map_or_else(unmade, |plan| told(data, &plan))
            })
        }
        "plain" => within(&given(input), |data| {
            let plan = guide_profile::outline(data, &Asked::new("The parade")).expect("a deck");
            json!(plan.write().expect("numbers that are finite"))
        }),
        "stamps" => within(&given(input), stamps),
        "whose" => within(&given(input), |data| {
            let asked = Asked { creator: "Rill", ..Asked::new("The parade") };
            let plan = guide_profile::outline(data, &asked).expect("a deck");
            let line = |p: &ProfilePage| format!("{} {}: {} ({}) [{}]", p.zone, p.title, p.notes, p.topic, p.body);
            json!(plan.pages.iter().filter(|p| p.layout == "card").map(line).collect::<Vec<_>>())
        }),
        "brief" => {
            let plan: ProfilePlan = strict(text(input, "plan"));
            within(&given(input), |data| outcome(profile_brief::prepare(data, &plan).map_err(|why| why.what)))
        }
        other => panic!("no op {other:?}"),
    })
}

// ---- profile-review --------------------------------------------------------------------------------------------------

fn choices(p: &Presentation) -> Value {
    let line = |c: &profile_reasons::Choice<'_>| {
        json!([
            c.index,
            c.slide.id,
            c.id,
            c.zone,
            c.copies,
            c.title(),
            c.field().map(|e| &e.id),
            c.answer(),
            c.unanswered(),
            c.question(),
            c.label()
        ])
    };
    json!(profile_reasons::choices(p).iter().map(line).collect::<Vec<_>>())
}

/// What the room reads of each slide, with nothing private in it: no note, credit, chapter's id or question.
fn read_by_the_room(p: &Presentation) -> Vec<String> {
    let questions: Vec<&str> = profile_reasons::choices(p).iter().map(profile_reasons::Choice::question).collect();
    let slide = |s: &Slide| {
        let words = room(s);
        let mut hidden = questions.clone();
        hidden.push("PRIVATE");
        if let Some(source) = &s.source {
            hidden.extend([source.credit.as_str(), &source.topic].into_iter().filter(|w| !w.is_empty()));
            hidden.extend(source.chapters.iter().map(String::as_str));
        }
        assert!(!hidden.iter().any(|w| words.contains(w)), "private words on slide {}", s.id);
        words
    };
    p.slides.iter().map(slide).collect()
}

fn talk(input: &Value) -> Value {
    let p: Presentation = read(text(input, "doc"));
    let missing = texts(input, "missing");
    let facts = |s: &Slide| {
        let kind = s.source.as_ref().map_or("row", |r| &r.kind);
        profile_plan::profile_facts(&s.elements, kind)
    };
    json!({
        "held": within(&source(field(input, "source")), |data| found(&p, Some(data), false, &missing)),
        "alone": found(&p, None, true, &[]),
        "pictures": profile_plan::picture_names(&p),
        "cards": profile_plan::picture_cards(&p),
        "uncovered": uncovered(&p),
        "facts": p.slides.iter().map(facts).collect::<Vec<_>>(),
        "choices": choices(&p),
        "room": read_by_the_room(&p),
        "sheet": profile_brief::cues(&p),
    })
}

/// `profile-review`: a talk checked, its choices and their answers, and its cues.
pub fn profile_review(input: &Value) -> Value {
    asked(input, |input| match text(input, "op") {
        "check" => {
            let p: Presentation = read(text(input, "doc"));
            let (measured, missing) = (flag(input, "measured"), texts(input, "missing"));
            let live = field(input, "source");
            if live.is_null() {
                return json!(found(&p, None, measured, &missing));
            }
            json!(within(&source(live), |data| found(&p, Some(data), measured, &missing)))
        }
        "talk" => talk(input),
        "choices" => choices(&read(text(input, "doc"))),
        "answer" => {
            let slide: Slide = read(text(input, "slide"));
            let mut answers = Vec::new();
            for words in texts(input, "words") {
                for notes in ["kept", "changed"] {
                    answers.push(outcome(profile_reasons::answer(&slide, &words, notes).map(|s| doc(&s))));
                }
            }
            let editable = slide.elements.iter().map(|e| profile_reasons::can_edit(Some(e))).collect::<Vec<_>>();
            json!({ "editable": editable, "none": profile_reasons::can_edit(None), "answers": answers })
        }
        "blocks" => {
            let notes = text(input, "notes").to_string();
            let mut out = Vec::new();
            for n in 1..=4 {
                let deck = DeckFocus { note: notes.clone(), ..DeckFocus::new() };
                let own = Slide { notes: notes.clone(), ..Slide::new("s") };
                let step = Slide { notes: " ".to_string(), deck: Some(deck), ..Slide::new("s") };
                for s in [own, step] {
                    let c = SpeakerCues::for_slide(&s, n);
                    let mut row = vec![json!(c.count), json!(c.split()), json!(c.warning())];
                    row.extend((-1..=4).map(|step| json!(c.at(step))));
                    out.push(Value::Array(row));
                }
            }
            Value::Array(out)
        }
        "sheet" => json!(profile_brief::cues(&read(text(input, "doc")))),
        other => panic!("no op {other:?}"),
    })
}
