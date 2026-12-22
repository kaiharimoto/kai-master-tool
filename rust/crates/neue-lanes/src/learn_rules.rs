//! `ai-rules`, in the shapes `ParityAiRules.kt` wrote Kotlin's answers.

use neue_core::ai::rules::ygo_org::{self, Status};
use neue_core::ai::rules::{wikitext, yugipedia};
use serde_json::{Value, json};

use crate::learn::{asked, digested, field, int, int_of, items, list, maybe, text, texts};

fn ruling(r: &wikitext::Ruling) -> Value {
    json!([r.question, r.answer, r.cite, r.section, r.source(), r.line()])
}

fn wiki(name: &str, section: i32, limit: i32) -> Value {
    json!([
        yugipedia::rulings_url(name),
        yugipedia::parse_url(name, None),
        yugipedia::parse_url(name, Some(section)),
        yugipedia::sections_url(name),
        yugipedia::search_url(name, 8),
        yugipedia::search_url(name, limit),
    ])
}

fn hits(json: &str) -> Value {
    yugipedia::search_hits(json).iter().map(|h| json!([h.title, h.url, h.snippet])).collect()
}

const STATUSES: [Status; 6] = [
    Status::Confirmed,
    Status::Unconfirmable,
    Status::Outdated,
    Status::Untranslated,
    Status::Retracted,
    Status::Unknown,
];

fn org(id: i32) -> Value {
    let raw = [
        Some("confirmed"),
        Some("unconfirmable"),
        Some("outdated"),
        Some("zombie"),
        Some("untranslated"),
        Some("Confirmed"),
        Some(""),
        None,
    ];
    json!([
        ygo_org::BASE,
        ygo_org::NOT_TCG,
        ygo_org::INDEX_URL,
        digested(ygo_org::ATTRIBUTION),
        digested(ygo_org::CAVEAT),
        ygo_org::MAX_QAS,
        ygo_org::card_url(id),
        ygo_org::qa_url(id),
        ygo_org::card_page(id),
        ygo_org::qa_page(id),
        yugipedia::ATTRIBUTION,
        yugipedia::API,
        STATUSES.map(|s| json!([s.word(), s.meaning(), s.shown()])),
        raw.map(|r| Status::of(r).word()),
    ])
}

fn index(input: &Value) -> Value {
    let index = ygo_org::index(text(input, "text")).expect("an index");
    let ids: Vec<i32> = list(input, "ids").iter().map(int_of).collect();
    let known = texts(input, "known");
    json!([
        index.size(),
        texts(input, "names").iter().map(|n| index.id(n)).collect::<Vec<_>>(),
        ids.iter().map(|id| index.names(*id)).collect::<Vec<_>>(),
        ids.iter().map(|id| index.name(*id, |_| false)).collect::<Vec<_>>(),
        ids.iter().map(|id| index.name(*id, |n| known.iter().any(|k| k == n))).collect::<Vec<_>>(),
    ])
}

fn card(json: &str) -> Value {
    match ygo_org::card(json) {
        Err(why) => json!(why),
        Ok(c) => {
            let notes =
                |s: &ygo_org::Section| s.notes.iter().map(|n| json!([n.text, n.translated, n.tcg])).collect::<Vec<_>>();
            let sections: Vec<Value> = c.sections.iter().map(|s| json!([s.label, notes(s)])).collect();
            json!([c.id, c.name, sections, c.faq_date, c.translated_date, c.outdated_notes, c.qa_ids])
        }
    }
}

fn qa(json: &str) -> Value {
    match ygo_org::qa(json) {
        Err(why) => json!(why),
        Ok(q) => {
            let (status, about) = (q.status.word(), (q.id, &q.cards));
            json!([about.0, about.1, q.question, q.answer, q.date, status, q.translated, q.tcg, q.precedent])
        }
    }
}

fn pick(v: &Value) -> Value {
    let ids = |v: &Value| items(v).iter().map(int_of).collect::<Vec<_>>();
    let with = (!v[1].is_null()).then(|| ids(&v[1]));
    json!(ygo_org::pick(&ids(&v[0]), with.as_deref(), int_of(&v[2])))
}

fn named(input: &Value) -> impl Fn(i32) -> Option<String> {
    let names = field(input, "names").clone();
    move |id| names.get(id.to_string()).and_then(Value::as_str).map(str::to_string)
}

/// `ai-rules`.
pub fn ai_rules(input: &Value) -> Value {
    asked(input, |input| match text(input, "op") {
        "plain" => json!(wikitext::plain(text(input, "text"))),
        "sections" => {
            wikitext::sections(text(input, "text")).iter().map(|s| json!([s.level, s.title, s.body])).collect()
        }
        "rulings" => wikitext::rulings(text(input, "text")).iter().map(ruling).collect(),
        "wiki" => {
            let (section, limit) = (int(input, "section"), int(input, "limit"));
            texts(input, "of").iter().map(|n| wiki(n, section, limit)).collect()
        }
        "answers" => texts(input, "of")
            .iter()
            .map(|t| json!([yugipedia::is_error(t), yugipedia::wikitext_of(t), yugipedia::has_sections(t)]))
            .collect(),
        "sectionIndex" => {
            yugipedia::section_index(text(input, "text"), &texts(input, "wanted")).iter().map(|x| json!(x)).collect()
        }
        "hits" => texts(input, "of").iter().map(|t| hits(t)).collect(),
        "org" => org(int(input, "id")),
        "index" => index(input),
        "indexes" => texts(input, "of").iter().map(|t| json!(ygo_org::index(t).err())).collect(),
        "card" => card(text(input, "text")),
        "qa" => qa(text(input, "text")),
        "pick" => list(input, "of").iter().map(pick).collect(),
        "names" => {
            let name = named(input);
            texts(input, "of").iter().map(|t| json!(ygo_org::names(t, &name))).collect()
        }
        "dates" => list(input, "of").iter().map(|d| json!(ygo_org::date_words(d.as_str()))).collect(),
        "org-text" => {
            let card = ygo_org::card(text(input, "card")).expect("a card");
            let qas: Vec<_> = texts(input, "qas").iter().map(|q| ygo_org::qa(q).expect("a Q&A")).collect();
            let total = usize::try_from(int(input, "total")).expect("a count");
            json!(ygo_org::text(&card, &qas, total, &named(input), maybe(input, "with")))
        }
        other => panic!("no such question: {other}"),
    })
}
