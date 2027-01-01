//! `core/ai/skills/BuiltInSkills.kt`: the skills the app ships, and the phase each came in. A skill Ai or the person writes
//! with the same name replaces the app's ([`super::skills::merge`]).
//!
//! Parity lane: `ai-skills`.

use crate::ai::rules::game_rules_skill;
use crate::kotlin;

use super::skills::Skill;
use super::{course_skills, deck_skills, effects_skills, mapper_skills, shootout_skills};

const APP_CONTROL: &str = r#"# Driving the app

## Find out where you are
- `app_state` first when a request depends on what is open. The <app_context> block already says the page and
  the open deck; call app_state for more (the selection, the webs).

## Decks
- Build a deck from scratch: `new_deck` with every card at once (main, extra, side). It opens and saves it.
  Then `set_groups` so the person sees the deck in its roles.
- Change the open deck: one `edit_deck` call with every change as ops, in order. It is one undo step.
  Use `set` for exact counts ("run 2 Ash") — it is the least surprising op.
- Another deck: `list_decks` → `open_deck` (the open one is saved first). Never edit a deck by id that is not open.
- A decklist pasted by the person, a ydke:// code or a .ydk: `import_deck`.
- Before you name a card you are unsure of: `search_cards` (by name or by what it does) or `card_info`.
  Tell the person when you guessed ("read ‘Ash’ as Ash Blossom & Joyous Spring").

## Groups (the Groups button)
- Groups are named sets of the deck's cards: Engine, Starters, Extenders, Hand traps, Board breakers, Bricks…
  Each card is in one group at most. `set_groups` with replace: true rebuilds them all.
- Good default groups for a competitive deck: Starters (one-card combos), Extenders, Engine (the rest of the
  combo), Hand traps, Board breakers, Garnets/Bricks (cards you never want to draw).

## Webs, siding (Format and Siding pages)
- A web is the field at one event. `create_web`, then `add_deck_to_web` for each deck (from the library, or
  from a decklist), with `share` in percent and `mine: true` for the person's own deck.
- A siding plan: `set_siding_plan` for one deck against one web deck, per turn (first / second), cards out
  of main or extra, cards in from the side deck, and why. As many in as out, only what the deck holds: one that could not be played is not saved.
  Where a plan stands for that turn the person is asked before it changes.

## Settings and everything else
- `get_settings` lists every setting with what it means; `set_setting` changes one.
- `run_action` does anything a shortcut does: TOGGLE_THEME, ZEN, IMMERSIVE, SCREENSHOT, TOGGLE_KEYS…
- `navigate` goes to a page. Take the person to what you made when it helps them see it.

## Manners
- Deleting asks the person by itself; do not ask twice in words first.
- After acting, say in a line what changed. Do not paste the whole list back unless asked."#;

const DECK_ASSESSMENT: &str = r#"# Assessing a deck

1. Read it whole: `get_deck` (and `validate_deck` for legality in the person's format).
2. Count what matters, from the card text (`card_info` when unsure what a card does), and put every number through
   a tool — never by hand:
   - **Starters**: cards that begin a full combo by themselves. `hand_odds` with the deck's Starters group (or
     the cards) gives the chance a hand opens one, going first and going second; `run_instrument` openings
     gives the deck's questions at once.
   - **Extenders**: keep going through one interruption.
   - **Non-engine**: hand traps (Ash Blossom, Infinite Impermanence, Effect Veiler, Droll & Lock Bird, Nibiru,
     Ghost Belle…), board breakers (Evenly Matched, Dark Ruler No More, Forbidden Droplet, Harpie's Feather
     Duster…), and floodgates. `run_instrument` ratios says how many a hand sees.
   - **Bricks**: cards that do nothing alone. Name them; `hand_odds` with a condition (Bricks<=1) says how often
     a hand holds too many.
3. The deck's plan going first and going second, in a sentence each. Its end board and what it plays through.
4. **Choke points**: which one card stops it (e.g. Ash on the searcher, Imperm on the starter, Nibiru after
   five summons). Say which hand traps it is most afraid of and whether it has outs.
5. Legality and the list's shape: 40 is the norm; say why when above. The extra deck: every card used by a line?
6. Recommend concretely — "−1 X, +1 Y, because …" — and ask about the change with `hand_odds` (with and
   without) before you say it helps. Propose it with `deck_propose`; it is made when the person says yes.

Keep the verdict short: strengths, weaknesses, the three changes that matter most."#;

const DECK_OPTIMIZE: &str = r#"# Optimizing a deck

A change is worth making when a measure says so. Work in this order, and say where you are.

1. **Plan.** Say what you will measure and why, in a few lines.
2. **Baseline.** `run_instrument` openings (going first and second) and card_web; `fx_state` for which cards play
   themselves; `mapper_starters` when the deck has mapped boards. Write the numbers down: they are what a change
   is held to.
3. **The field.** `field_profile` and `field_compare` for how lists like this one are built and what they play
   against; `matchup_matrix` and `compare_versions` for the person's own games, each rate with its n.
4. **The person's judgments.** `shootout_results` for how their hands rate each card, and the playbook
   (`playbook_search`) by matchup and by card. Name any playbook line a cut breaks.
5. **Hypotheses.** Each idea with the metric that would prove it: "−1 Droll, +1 Ash raises Opens with interaction
   going second". `similar_cards` finds the cards for a role.
6. **Test.** `hand_odds` with with/without for a hand's odds; `deck_compare` on the same seed for boards;
   `mapper_stress` for what the boards and starters keep through the field's hand traps; `deck_ratios` for the
   engine's ratios, every ±1 swap on the same hands through the field's interruptions, called by Holm;
   `run_instrument` with out/in for a study of the change. Keep only a gain that clears its range.
7. **Propose.** `deck_propose` with the ops, why, the evidence (each tool and what it gave) and what it should do
   (before, after, range). It is applied on the person's yes.
8. **Siding.** `side_coverage` once the main deck is settled.
9. **Write it up** in the guide, each number from a tool.

Rules:
- No percentage from memory. A number is a tool's, or the person's, or marked (estimate).
- A change with no metric is marked (judgment), and says whose judgment.
- Never edit the deck yourself for a change that is your idea: propose it."#;

const YGOPRODECK_TOURNAMENTS: &str = r#"# YGOPRODeck tournament decks

- `ygopro_tournament_decks` lists recent tournament decklists from YGOPRODeck's curated meta decks: deck name,
  event, placement, player count, format and date, newest first. `tier`: 1 locals, 2 regionals and WCQs,
  3 nationals and YCS, 4 Worlds. Default tier 2 and up. Filter with `archetype`, `event`, `format`, `days`;
  `page` goes back further. **A past format**: as_of (a day, yyyy-MM-dd) reads the lists of the days up to
  that day instead, dated by each event, and keeps only those legal then; say the day and the banlist used.
- `ygopro_deck` shows one list in full with card names; `import_ygopro_deck` copies it into the library or a web.
  Both take any deck number, including the one at the end of a ygoprodeck.com/deck/… address.
- **By player**: YGOPRODeck's deck lists cannot be filtered by player, so `ygopro_player` reads the site's
  player pages: every top a player has, newest first, with the list's deck number where one is published.
  Asked for someone's list ("Rowan Hale's Lanterns"), use `ygopro_player` first, then `ygopro_deck` on the
  number; a top without a number has no published list — say so. `player` on `ygopro_tournament_decks`
  only filters the recent pages.
- Always say where results come from ("YGOPRODeck, regionals and up, last 30 days") and how many decks the claim
  rests on. A handful of tops is a signal, not a meta.
- Placement matters more than presence: a win at a 250-player event says more than a top 8 at 20 players.
- Read a list for its choices, not its core: the flex slots, the side deck (what the pilot feared), the hand
  trap mix, the ratios. Compare two lists of one strategy by what differs.
- Formats: TCG and OCG have different banlists; Genesys decks use a points system and are a different game —
  never mix them into a TCG field. The app's own format is in <app_context>.
- If the source fails or has nothing, say so plainly; never fill the gap from memory as if it were data."#;

const FORMAT_WEBS: &str = r#"# Building a web for an event

A web is the field the person expects at one event. Build it like this:

1. **Ask what you need**, one question at a time when it is missing: the event (name, date), the format
   (TCG/OCG), its size, and which deck the person will play (a library deck, or one to build).
2. **Read what is topping**: `ygopro_field_snapshot` for the format and a window of recent results (30–60 days;
  shorter right after a banlist). It groups decks into strategies with a **share of top cuts** — not a share
  of the field. Strong decks top more often than they are played, so they look bigger there than they are at
  the tables, and a popular deck that rarely tops looks smaller. For a past event, or to compare formats, give
  as_of (the event's day): the window then ends that day, and lists illegal on that day's banlist or holding
  cards not yet out are left out. Say the window and the list the answer names; if it says the window is
  shorter than asked, say that too.
   `weighting` budget (the default) gives each event one budget and newer results more; `trend` compares with the
   window before, banlists marked. `field_profile` says what the field interrupts with and sides; `field_compare`
   puts the person's list against the lists of its own strategy.
3. **Choose the decks**: the strategies that together cover about 85% of the top cuts, usually 5–9. Fold a
   strategy under 3% into "other" unless the person asks for it. Adjust for what you know of the event
   (a local skews to what its players own; the person may know their scene — ask).
4. **Set the shares as the field, not the tops**: a web's share is the share of the *players* expected at
   the event, and it weights the expected win rate and the practice plan. When that matters, ask the person
   what their scene plays, or estimate the field separately (pull strong decks down, popular rogue decks up)
   and say it is an estimate; never copy top-cut shares in as the field without saying so in the web's notes.
   Give every share its source (share_source: tops, estimate or hand), so the page says where the number came from.
5. **Make it**: `create_web` (named after the event, notes with the date, format, size and your sources — say
   whether the shares are top cuts or a field estimate), then for each strategy `import_ygopro_deck` with its
   representative deck number into the web, with its `share`. Add the person's own deck with `add_deck_to_web`
   (deck_id from the library) and `mine: true`. Shares should sum to about 100.
6. **Write the web's notes** with `memory` (scope web): per deck, its plan, what it fears, and the choke points
   that matter for the person's deck. Short entries.
7. **Offer siding**: for each matchup with a real share, a plan going first and going second
   (`set_siding_plan`), from the person's side deck; balanced in and out; the why in a sentence.
8. **Tell the person** what the web says in three lines: the top decks, the person's hardest matchup, and the
   side-deck cards that matter most. Take them to Format (`navigate`).

Rebuild, don't pile on: when asked to update a web, adjust shares and swap lists rather than adding duplicates."#;

const SIDING: &str = r#"# Siding plans

- A plan is per matchup and per turn. **Going first** you want interaction that stops their turn two
  (floodgates, traps, more negates) and fewer cards that only answer boards. **Going second** you want board
  breakers and hand traps that stop their turn one, and fewer traps and floodgates.
- Take out, in order: cards that are dead in the matchup (a hand trap that has no target, a floodgate that does
  not touch them), then your weakest non-engine, then — rarely — a copy of an engine piece. Never cut starters
  to fit side cards unless the deck is overloaded.
- Bring in only what the side deck holds. As many in as out, or the plan is not saved.
- Know their choke points and your own: side what beats their key card, and cut what their deck blanks.
- Write the why in one sentence the person will remember at the table ("Their turn one is all Special Summons:
  Droll does nothing, Veiler stops Diabellstar").
- `get_siding` shows what is there; `set_siding_plan` writes one turn's plan. Where one stands already it asks the person,
  who sees both, and nothing changes until their yes."#;

/// A phase, a name, a description and a body.
type Shipped = (i32, &'static str, &'static str, String);

/// What the app's first two phases brought.
fn first() -> Vec<Shipped> {
    vec![
        (2, game_rules_skill::NAME, game_rules_skill::DESCRIPTION, game_rules_skill::BODY.to_string()),
        (
            1,
            "app-control",
            "How to drive Neue Master Tool: which tool does what, and the order that works.",
            APP_CONTROL.to_string(),
        ),
        (
            1,
            "deck-assessment",
            "Judging a decklist: ratios, engine and non-engine, choke points, and what to change.",
            DECK_ASSESSMENT.to_string(),
        ),
        (
            2,
            "deck-optimize",
            "Making a deck better, measured: a baseline, the field, the person's judgments, each idea tested, then proposed.",
            DECK_OPTIMIZE.to_string(),
        ),
        (
            2,
            "ygoprodeck-tournaments",
            "Finding recent tournament results and decklists on YGOPRODeck, and reading them well.",
            YGOPRODECK_TOURNAMENTS.to_string(),
        ),
        (
            2,
            "format-webs",
            "Building a web of decks for an event: the expected field, shares, the person's deck, notes and siding.",
            FORMAT_WEBS.to_string(),
        ),
        (
            2,
            "siding",
            "Writing siding plans: what to take out and bring in, going first and going second, and why.",
            SIDING.to_string(),
        ),
    ]
}

/// What the third did: everything Ai learns by.
fn learning() -> Vec<Shipped> {
    vec![
        (3, deck_skills::FINE_TUNING_NAME, deck_skills::FINE_TUNING_DESCRIPTION, deck_skills::fine_tuning()),
        (3, deck_skills::SELF_STUDY_NAME, deck_skills::SELF_STUDY_DESCRIPTION, deck_skills::self_study()),
        (
            3,
            deck_skills::FIRST_PRINCIPLES_NAME,
            deck_skills::FIRST_PRINCIPLES_DESCRIPTION,
            deck_skills::first_principles(),
        ),
        (3, deck_skills::SEMINAR_NAME, deck_skills::SEMINAR_DESCRIPTION, deck_skills::seminar()),
        (3, deck_skills::ABOUT_YOU_NAME, deck_skills::ABOUT_YOU_DESCRIPTION, deck_skills::ABOUT_YOU.to_string()),
        (
            3,
            deck_skills::TOURNAMENT_PREP_NAME,
            deck_skills::TOURNAMENT_PREP_DESCRIPTION,
            deck_skills::TOURNAMENT_PREP.to_string(),
        ),
        (
            3,
            deck_skills::DECK_FROM_PICTURE_NAME,
            deck_skills::DECK_FROM_PICTURE_DESCRIPTION,
            deck_skills::DECK_FROM_PICTURE.to_string(),
        ),
        (
            3,
            deck_skills::DECK_FROM_VIDEO_NAME,
            deck_skills::DECK_FROM_VIDEO_DESCRIPTION,
            deck_skills::DECK_FROM_VIDEO.to_string(),
        ),
        (
            3,
            deck_skills::REFACTOR_GUIDE_NAME,
            deck_skills::REFACTOR_GUIDE_DESCRIPTION,
            deck_skills::REFACTOR_GUIDE.to_string(),
        ),
        (3, deck_skills::WRITE_GUIDE_NAME, deck_skills::WRITE_GUIDE_DESCRIPTION, deck_skills::write_guide()),
        (
            3,
            deck_skills::DECK_PROFILE_NAME,
            deck_skills::DECK_PROFILE_DESCRIPTION,
            deck_skills::DECK_PROFILE.to_string(),
        ),
        (
            3,
            deck_skills::SLIDE_DESIGN_NAME,
            deck_skills::SLIDE_DESIGN_DESCRIPTION,
            deck_skills::SLIDE_DESIGN.to_string(),
        ),
        (3, deck_skills::RESTYLE_NAME, deck_skills::RESTYLE_DESCRIPTION, deck_skills::RESTYLE.to_string()),
        (3, deck_skills::DUEL_TABLE_NAME, deck_skills::DUEL_TABLE_DESCRIPTION, deck_skills::DUEL_TABLE.to_string()),
        (3, deck_skills::AI_WORLD_NAME, deck_skills::AI_WORLD_DESCRIPTION, deck_skills::AI_WORLD.to_string()),
        (3, deck_skills::WORLD_APP_NAME, deck_skills::WORLD_APP_DESCRIPTION, deck_skills::WORLD_APP.to_string()),
        (3, shootout_skills::JUDGE_NAME, shootout_skills::JUDGE_DESCRIPTION, shootout_skills::JUDGE.to_string()),
        (
            3,
            shootout_skills::INTERVIEW_NAME,
            shootout_skills::INTERVIEW_DESCRIPTION,
            shootout_skills::INTERVIEW.to_string(),
        ),
        (3, shootout_skills::PRIORS_NAME, shootout_skills::PRIORS_DESCRIPTION, shootout_skills::PRIORS.to_string()),
        (3, effects_skills::AUTHOR_NAME, effects_skills::AUTHOR_DESCRIPTION, effects_skills::AUTHOR.to_string()),
        (3, course_skills::STUDY_NAME, course_skills::STUDY_DESCRIPTION, course_skills::STUDY.to_string()),
        (3, course_skills::REPLAY_NAME, course_skills::REPLAY_DESCRIPTION, course_skills::REPLAY.to_string()),
        (
            3,
            course_skills::CONSOLIDATE_NAME,
            course_skills::CONSOLIDATE_DESCRIPTION,
            course_skills::CONSOLIDATE.to_string(),
        ),
        (3, course_skills::DISTIL_NAME, course_skills::DISTIL_DESCRIPTION, course_skills::DISTIL.to_string()),
        (
            3,
            mapper_skills::GAMEPLAY_MAPPER_NAME,
            mapper_skills::GAMEPLAY_MAPPER_DESCRIPTION,
            mapper_skills::GAMEPLAY_MAPPER.to_string(),
        ),
    ]
}

fn catalogue() -> Vec<(i32, Skill)> {
    first()
        .into_iter()
        .chain(learning())
        .map(|(phase, name, description, body)| {
            let (name, description) = (name.to_string(), description.to_string());
            (phase, Skill { name, description, body: kotlin::trim(&body).to_string(), built_in: true })
        })
        .collect()
}

/// `BuiltInSkills.upTo(phase)`: the skills a build that has shipped up to `phase` carries.
#[must_use]
pub fn up_to(phase: i32) -> Vec<Skill> {
    catalogue().into_iter().filter(|(p, _)| *p <= phase).map(|(_, skill)| skill).collect()
}

/// `BuiltInSkills.all`.
#[must_use]
pub fn all() -> Vec<Skill> {
    catalogue().into_iter().map(|(_, skill)| skill).collect()
}
