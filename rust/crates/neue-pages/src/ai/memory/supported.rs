//! What the person's later games bore out (`AiState.hypotheses`, `promoteHypothesis`), while the brain's insights are on: each
//! hypothesis they supported, made an entry of the deck's playbook by the person's own click. No tool reaches this.

use neue_core::ai::brain::brain_checks;
use neue_core::ai::brain::insight::hypotheses::{self, Hypothesis, SUPPORTED};
use neue_core::ai::brain::insight::promotion;
use neue_core::ai::playbook::playbook;
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Node};
use neue_kit::press::Press;
use skia_safe::textlayout::TextAlign;

use super::{on_disk, on_disk_as, to_disk};
use crate::library::now;
use crate::playbooks;
use crate::prep::Prep;
use crate::shell::App;

/// One's *Add to the playbook*, by its id.
pub(super) const ADD: &str = "ai:insight:add:";

/// Every hypothesis of `deck` as the games logged since say, kept so where they say something new.
fn judged(app: &App, deck: &str) -> Result<Vec<Hypothesis>, String> {
    let Some(root) = app.folder.as_ref().filter(|_| app.settings().ai.brain_insights) else { return Ok(Vec::new()) };
    let path = hypotheses::path(deck);
    let stored = on_disk_as(root, &path, hypotheses::read_or_none)?;
    let Some(prep) = app.held::<Prep>().filter(|_| !stored.is_empty()) else { return Ok(stored) };
    let next = hypotheses::judge(&stored, &prep.read_ledger(app, Some(deck), None).all, deck, now());
    if next != stored {
        to_disk(root, &path, &hypotheses::write(&next)?)?;
    }
    Ok(next)
}

/// Those the person's games supported.
pub(super) fn of(app: &App, deck: &str) -> Vec<Hypothesis> {
    // Ones that cannot be read are not shown: the list under them says what it knows without them.
    judged(app, deck).unwrap_or_default().into_iter().filter(|h| h.status == SUPPORTED).collect()
}

/// `promoteHypothesis(deck, id)`: what was done, in words.
pub(super) fn add(app: &App, deck: &str, id: &str) -> Result<String, String> {
    if !app.settings().ai.brain_insights {
        return Err(
            "The brain's insights are off: turn them on in Settings \u{203a} Assistant \u{203a} Studies & memory."
                .into(),
        );
    }
    let mut all = judged(app, deck)?;
    let of = all.iter_mut().find(|h| h.id == id).ok_or_else(|| format!("No hypothesis {id} on this deck."))?;
    if let Some(why) = promotion::refusal(of) {
        return Err(format!("Not added: {why}."));
    }
    let card = app.builder.cards.by_id(CardId(of.card)).ok_or("Its card is not in the pool now.")?.name.clone();
    let root = app.folder.as_ref().ok_or("There is no folder to keep it in.")?;
    // Read first: a record that does not read is never written over, and an entry is not left without its own.
    let checks = brain_checks::path(deck);
    let mut records = on_disk_as(root, &checks, brain_checks::read_or_none)?;
    let said = playbooks::keep(app, deck, &[promotion::draft(of, &card)], None);
    let book = playbook::read(on_disk(root, &playbook::path(deck))?.as_deref(), deck);
    let from = promotion::source_ref(of);
    let entries = book.map(|book| book.entries).unwrap_or_default();
    let Some(play) = entries.iter().find(|e| e.sources.iter().any(|s| s.ref_ == from)) else {
        return Err(if kotlin::is_blank(&said) { "The playbook did not keep it.".into() } else { said });
    };
    records.push(promotion::record(play, of, now()));
    to_disk(root, &checks, &brain_checks::write(&records))?;
    of.promoted.clone_from(&play.id);
    to_disk(root, &hypotheses::path(deck), &hypotheses::write(&all)?)?;
    Ok(format!("Added to the playbook as {}, measured by your games since {id} was registered.", play.id))
}

/// One as it is said, with its action or what came of it.
pub(super) fn row(kit: &Kit, of: &Hypothesis) -> Node {
    let words = format!("Supported by your games: {}", of.statement);
    let words = kit.nu_text(&words, Role::Text, kit.colors.ink, Some(2), TextAlign::Left);
    let beside = if kotlin::is_blank(&of.promoted) {
        let press = Press::new(format!("{ADD}{}", of.id));
        kit.action("Add to the playbook", ActionStyle::default()).pressing(press)
    } else {
        kit.label(&format!("In the playbook as {}", of.promoted), true)
    };
    Node::row(kit.px(8.0), Bias::CENTER, vec![words.weighted(1.0, true), beside])
}
