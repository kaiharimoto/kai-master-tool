//! `ai-skills`, in the shapes `ParityAiSkills.kt` wrote Kotlin's answers.

use neue_core::ai::report::book::book_style;
use neue_core::ai::rules::{game_rules_skill, rules_primer};
use neue_core::ai::skills::skills::{self, Skill};
use neue_core::ai::skills::{
    built_in_skills, course_skills, deck_skills, effects_skills, mapper_skills, shootout_skills,
};
use serde_json::{Value, json};

use crate::learn::{asked, digested, flag, int, list, maybe, text, texts};

fn shown(s: &Skill) -> Value {
    json!([s.name, s.description, s.body, s.built_in])
}

fn skills_of(input: &Value, key: &str) -> Vec<Skill> {
    let text = |v: &Value| v.as_str().expect("text").to_string();
    list(input, key)
        .iter()
        .map(|s| Skill {
            name: text(&s[0]),
            description: text(&s[1]),
            body: text(&s[2]),
            built_in: s[3].as_bool().expect("a Boolean"),
        })
        .collect()
}

fn shipped(name: &str) -> String {
    match name {
        "PLAYBOOK_STEP" => deck_skills::PLAYBOOK_STEP,
        "MATCHUP_STEP" => deck_skills::MATCHUP_STEP,
        "FINE_TUNING" => return deck_skills::fine_tuning(),
        "SELF_STUDY" => return deck_skills::self_study(),
        "FIRST_PRINCIPLES" => return deck_skills::first_principles(),
        "SEMINAR" => return deck_skills::seminar(),
        "ABOUT_YOU" => deck_skills::ABOUT_YOU,
        "TOURNAMENT_PREP" => deck_skills::TOURNAMENT_PREP,
        "DECK_FROM_PICTURE" => deck_skills::DECK_FROM_PICTURE,
        "DECK_FROM_VIDEO" => deck_skills::DECK_FROM_VIDEO,
        "REFACTOR_GUIDE" => deck_skills::REFACTOR_GUIDE,
        "WRITE_GUIDE" => return deck_skills::write_guide(),
        "DECK_PROFILE" => deck_skills::DECK_PROFILE,
        "SLIDE_DESIGN" => deck_skills::SLIDE_DESIGN,
        "RESTYLE" => deck_skills::RESTYLE,
        "DUEL_TABLE" => deck_skills::DUEL_TABLE,
        "AI_WORLD" => deck_skills::AI_WORLD,
        "WORLD_APP" => deck_skills::WORLD_APP,
        "STUDY" => course_skills::STUDY,
        "REPLAY" => course_skills::REPLAY,
        "CONSOLIDATE" => course_skills::CONSOLIDATE,
        "DISTIL" => course_skills::DISTIL,
        "AUTHOR" => effects_skills::AUTHOR,
        "GAMEPLAY_MAPPER" => mapper_skills::GAMEPLAY_MAPPER,
        "JUDGE" => shootout_skills::JUDGE,
        "PRIORS" => shootout_skills::PRIORS,
        "INTERVIEW" => shootout_skills::INTERVIEW,
        "GAME_RULES" => game_rules_skill::BODY,
        "PRIMER" => rules_primer::TEXT,
        "OFFICIAL" => rules_primer::OFFICIAL,
        "EDITORIAL" => book_style::EDITORIAL,
        other => panic!("no such text: {other}"),
    }
    .to_string()
}

/// `ai-skills`.
pub fn ai_skills(input: &Value) -> Value {
    asked(input, |input| match text(input, "op") {
        "text" => digested(&shipped(text(input, "name"))),
        "upTo" => built_in_skills::up_to(int(input, "phase"))
            .iter()
            .map(|s| json!([s.name, digested(&s.description), digested(&s.body), s.built_in]))
            .collect(),
        "all" => {
            let all = built_in_skills::all();
            let names: Vec<&str> = all.iter().map(|s| s.name.as_str()).collect();
            let files: Vec<Value> = all.iter().map(|s| digested(&s.render())).collect();
            json!([names, digested(&skills::index(&all)), files])
        }
        "readBack" => built_in_skills::all()
            .into_iter()
            .map(|s| json!(skills::parse(&s.render(), None, true) == Some(s)))
            .collect(),
        "parse" => skills::parse(text(input, "text"), maybe(input, "fallback"), flag(input, "builtIn"))
            .map_or(Value::Null, |s| shown(&s)),
        "slug" => texts(input, "of").iter().map(|n| json!([skills::slug(n), skills::path(n)])).collect(),
        "isPath" => texts(input, "of").iter().map(|p| json!(skills::is_path(p))).collect(),
        "merge" => {
            let all = skills::merge(&skills_of(input, "app"), &skills_of(input, "own"));
            let files: Vec<String> = all.iter().map(Skill::render).collect();
            json!([all.iter().map(shown).collect::<Vec<_>>(), skills::index(&all), files])
        }
        "index" => json!(skills::index(&skills_of(input, "of"))),
        other => panic!("no such question: {other}"),
    })
}
