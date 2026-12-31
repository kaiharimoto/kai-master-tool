//! Rules nobody pressed for: what Ai drafts of a mistake it was told of, and what the app notices by itself. All of them only watch
//! until the person says yes, and none of this sets a rule's hand, a yes, or whose a rule is but Ai's or the app's.

use neue_core::ai::brain::brain_items;
use neue_core::ai::check::fact_check::Check;
use neue_core::ai::lint::notice::{self, WAITING};
use neue_core::ai::lint::rule::{self, EVERY, Mistake, NOTICED, Says};
use neue_core::ai::lint::standing::{self, Made, Standing};
use neue_core::ai::lint::{forms, rule::AI};
use neue_core::ai::playbook::playbook::Play;

use super::of;
use crate::library::now;
use crate::shell::App;
use crate::tools::files;

/// What became of a draft.
pub(crate) struct Drafted {
    /// Whether it is new, was there, or is one the person took away.
    pub made: Made,
    /// What it says.
    pub says: String,
    /// How it stands now.
    pub stands: Standing,
}

/// A rule of `deck`'s drafted by Ai, which only watches.
///
/// # Errors
///
/// It is no rule, or there is no room for one more, in words.
pub(crate) fn by_ai(app: &App, deck: &str, says: Says, mistake: Mistake) -> Result<Drafted, String> {
    drafted(app, deck, says, AI, mistake)
}

fn drafted(app: &App, deck: &str, says: Says, from: &str, mistake: Mistake) -> Result<Drafted, String> {
    let all = of(app, deck)?;
    let held = super::held(app, deck);
    let cards = &app.builder.cards;
    let sentence = forms::sentence(&says);
    let home = forms::home(&says, cards, deck, false).to_string();
    let mut rules = if home == EVERY { all.every } else { all.own };
    let id = rule::id(&says);
    let stands = |rules: &rule::Rules| rules.rule(&id).map_or(Standing::Unknown, |r| standing::stands(r, &held, cards));
    match rules.rule(&id) {
        // Found again as it was, it is no second mistake.
        Some(was) if was.mistakes.iter().any(|m| m.place == mistake.place && m.claim == mistake.claim) => {
            let made = if was.hand.is_empty() { Made::Again(id.clone()) } else { Made::Refused(id.clone()) };
            return Ok(Drafted { made, says: sentence, stands: stands(&rules) });
        }
        None if notice::waiting(&rules) >= WAITING => {
            return Err(format!(
                "{WAITING} rules wait for the person\u{2019}s first look already: no more are drafted until they have said yes or no to some"
            ));
        }
        _ => {}
    }
    let made = standing::make(&mut rules, says, from, mistake, &held, cards)?;
    files::write(app, &rule::path(&home), &rule::write(&rules).map_err(|why| why.what)?)?;
    Ok(Drafted { made, says: sentence, stands: stands(&rules) })
}

/// What the app noticed made a rule that watches, and said to the person where it is a new one. Where none can be made of it nothing
/// is lost: what was wrong was refused or put right already.
fn noticed(app: &App, deck: &str, (says, mistake): (Says, Mistake)) -> Option<String> {
    let new = drafted(app, deck, says, NOTICED, mistake).ok()?;
    let waits = matches!((&new.made, &new.stands), (Made::New(_), Standing::Watches));
    waits.then(|| format!("A mistake was noticed. A rule waits for your yes in the brain, under Rules: {}", new.says))
}

/// Whether the person said it, however sure Ai was as it wrote it down: no mistake of Ai's then.
pub(crate) fn persons(p: &Play) -> bool {
    p.sources.iter().any(|s| brain_items::said_by_person(&s.ref_))
}

/// The engine found that `p`, an entry of Ai's that had stood, cannot be played past step `at`: `found` says how.
pub(crate) fn run_disproved(app: &App, deck: &str, p: &Play, (at, found): (i32, &str)) -> Option<String> {
    noticed(app, deck, notice::of_run(p, at, found, now(), &app.builder.cards)?)
}

/// The claims a check of Ai's answer found wrong, one rule each.
pub(crate) fn answer_checked(app: &App, deck: &str, check: &Check) -> Vec<String> {
    let of = |c| notice::of_fact(c, now(), &app.builder.cards);
    check.wrong().filter_map(of).filter_map(|found| noticed(app, deck, found)).collect()
}
