//! What a pass is worth once what it beat, or the rules it was won under, are no more.

use std::rc::Rc;

use neue_core::duel::effects::card_script::{CardScript, FxVocab, Op, Rel};
use neue_core::duel::effects::fx_check::FxReport;
use neue_core::duel::effects::fx_codec::{FxCodec, FxRead};
use neue_core::duel::effects::fx_library::FxEntry;
use neue_core::duel::effects::fx_ref;
use neue_core::duel::effects::fx_trust::{FxPlayed, FxTrust};
use neue_core::duel::matches::match_table::PAIRING;
use neue_core::duel::matches::series::playbook_series_record as record;
use neue_core::duel::search::search_version::{self, BUILT_IN, GateRecord, SearchVersion};
use neue_core::sync::sha256;

/// A Spell of the reference cards' that asks which of two things it does.
const CROSSROADS: i32 = 900_000_038;

/// Version `n`, made from `parent` by a step and judged so.
fn made(n: i32, parent: i32, step: &str, pass: bool, pairing: i32) -> SearchVersion {
    let verdict =
        GateRecord { wins: 14, losses: 2, ties: 8, p: 0.01, bar: 0.05, pass, bench: "b".to_string(), at: 0, pairing };
    let from = if parent == 0 { search_version::v0() } else { SearchVersion::new(parent) };
    SearchVersion { verdict: Some(verdict), ..search_version::apply(&from, step, n, 0) }
}

fn used(files: &[SearchVersion]) -> i32 {
    search_version::in_use(&search_version::all(files)).n
}

/// B1755: v5 beat v2 alone. Asked again by the rules as they are, v2 lost to the search as it was written, and v5 was never set
/// against that one.
#[test]
fn a_version_is_in_use_only_while_what_it_beat_stands() {
    let (v2, v5) = (made(2, 0, "hold up", true, PAIRING), made(5, 2, "damage up", true, PAIRING));
    assert_eq!(used(&[v2.clone(), v5.clone()]), 5);
    // One that won under earlier rules keeps its place until it is asked again.
    assert_eq!(used(&[made(2, 0, "hold up", true, 2), v5.clone()]), 5);
    let fell = made(2, 0, "hold up", false, PAIRING);
    assert_eq!(used(&[fell.clone(), v5.clone()]), 0);
    assert_eq!(used(&[fell.clone(), made(3, 0, "hand up", true, PAIRING), v5.clone()]), 3);
    // Nothing is known against a parent whose file could not be read.
    assert_eq!(used(std::slice::from_ref(&v5)), 5);
    // A file made by hand that is its own parent leads nowhere.
    assert_eq!(used(&[SearchVersion { parent: Some(5), ..v5 }]), 5);
}

/// Its weights are asked anew against the one in use, once, as a version of its own; its own answer stays.
#[test]
fn what_beat_a_version_that_fell_is_asked_anew_once() {
    let (fell, v5) = (made(2, 0, "hold up", false, PAIRING), made(5, 2, "damage up", true, PAIRING));
    let mut all = search_version::all(&[fell, v5.clone()]);
    let anew = search_version::asked_anew(&all, 7).expect("it is asked");
    assert_eq!((anew.n, anew.parent, anew.at, anew.verdict.is_none()), (6, Some(0), 7, true));
    assert_ne!(anew.source, BUILT_IN);
    assert_eq!((anew.weights.damage, anew.hold), (v5.weights.damage, v5.hold));
    // It shares its chance of a lucky pass with all that were tried against the one in use: v1, v2, v5 and itself.
    all.push(anew);
    assert_eq!(search_version::attempts(&all[4], &all), 4);
    assert_eq!(search_version::attempts(&all[3], &all), 3);
    assert_eq!(search_version::asked_anew(&all, 8), None);
    let stands = [made(2, 0, "hold up", true, PAIRING), v5];
    assert_eq!(search_version::asked_anew(&search_version::all(&stands), 7), None);
}

/// A run of a deck's playbook passed before the rules were mended, and its record names none: its lines are not offered, nor
/// read at the table, until it passes again.
#[test]
fn a_playbook_s_pass_of_earlier_rules_offers_nothing() {
    let kept = r#"{"deck":"d","print":"p","pass":true,"words":"ahead","at":1,"use":true,"attempts":{"p":1}}"#;
    let was = record::read(Some(kept)).expect("it reads");
    assert_eq!(was.offer(Some("p")), (false, "It passed under earlier rules: run it again to offer it."));
    assert!(!was.used(Some("p")));
    let (off, why) = was.withdrawn(Some("p")).expect("the switch goes off");
    assert!(!off.in_use && off.pass && why.ends_with("run it again to offer it."), "{why}");
    // Another candidate's run on the deck says nothing of this one.
    assert!(!record::tried(Some(&was), "d", "p").offer(Some("p")).0);
    let again = record::after(Some(&was), "d", "p", true, "ahead", 2);
    assert!(record::read(Some(&record::write(&again))).expect("it reads").used(Some("p")));
}

/// B1757: a card whose text has the other player choose was played with its user choosing. What was worked out of such a card
/// then is stale, whatever its print was; of every other card nothing is.
#[test]
fn only_what_the_other_player_chooses_in_has_another_print() {
    let script = |who| {
        let mut script = fx_ref::all_scripts().into_iter().find(|s| s.card == CROSSROADS).expect("the card");
        let Op::Choose(choose) = &mut script.effects[0].does[0].op else { panic!("a choice of two") };
        choose.who = who;
        script
    };
    let print = |s: CardScript| {
        let (card, hash) = (s.card, FxCodec::hash(&s));
        let mut entry = FxEntry::new(card);
        entry.source_hash = Some("h".to_string());
        entry.report = Some(FxReport { card, findings: Vec::new() });
        entry.compiled = Some(FxRead::Script(s));
        let trust = FxTrust::new(vec![(card, entry)], FxPlayed::default(), Rc::new(|c| c));
        assert_eq!(trust.hash(card).as_ref(), Some(&hash), "its script is used");
        let as_before = format!("engine {}|{card}:{hash}", FxVocab::ENGINE);
        (trust.library(&[card]), sha256::hex_text(&as_before)[..12].to_string())
    };
    let (yours, before) = print(script(Rel::You));
    assert_eq!(yours, before);
    let (theirs, before) = print(script(Rel::Them));
    assert_ne!(theirs, before);
}
