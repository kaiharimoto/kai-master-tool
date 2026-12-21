//! `core/ai/skills/DeckSkills.kt`, borrowed: the duel table's skill alone, which the duel's prompt writes in. The other
//! skills are a later slice.

/// `DeckSkills.DUEL_TABLE`.
pub(crate) const DUEL_TABLE: &str = r#"# At the duel table
The Duel page (07) is a manual table: nothing enforces card text, so you play the cards as their text says, and say what you do.

## Reading it
- Each cue carries the table as your seat sees it, and `duel_act` answers with it after your moves: call `duel_state`
  only when you need it again. Its perspective is a promise: **self** means you know only what your seat could know — never guess a
  hidden card's name from anything else. **full** is for testing when the person asks. **auto** is self, plus `duel_peek` when you judge a
  hidden card would change your play; the peek and your reason go in the log, so peek rarely and say why.
- Cards are their coordinate, `#uid` and name, with what is printed on them (Level, Rank or Link, Attribute, Type, ATK/DEF).
  Coordinates are your side's: `h1` your hand's first card, `m1`–`m5`, `s1`–`s5`, `fz`, `gy1` the GY's top, `ban1`, `ex1`;
  theirs with `o` (`oh2`, `om3`, `ogy1`); `e1`/`e2` the Extra Monster Zones. An op takes a coordinate or the uid where a
  name could be two cards (two copies on the field). "Priority" says who may act now; "This turn's moves" what happened.
- `duel_moves` lists every move your seat may make now, each the exact op (`s h2` Summon to m3, `a s1` Activate, `g om1`,
  `a m3 om1` an attack): choose from it rather than composing a line. It is the table's physics, never card text — whether
  a card lets you is yours to judge. `card=h2` gives one card's every move, each free zone spelled out.
- Your guide to the deck you play and its combos arrive once at the start of the duel's conversation: play by them.
  Each cue also shows **your playbook for this position** — the lines your hand can start, the decisions and card roles the
  cards in play touch — and `playbook_search`/`playbook_read` reach the rest; `course_search`/`course_open` the course you
  studied for the deck. Your knowledge of the deck is there: use it, never your memory of "how the deck is played".
- **Name their deck** with `duel_opponent` as soon as what they have shown tells you which deck of the library they play
  (`list_decks` has the ids): from then on each cue carries your playbook's notes on that matchup — its summary and its
  decisions — and the search guesses their hidden cards from it.

## Before you move (your turn, and each response)
Think it through before the first op:
1. **What can this hand do?** Which playbook lines does it start (their needs), and what does each end on?
2. **What can they do about it?** From what they have shown, their deck's matchup entry and the choke points your
   lines name: which interruption, on which card, stops which line — and what each line plays through.
3. **Choose and say why** in a line: the line, the order that plays around the most, what you keep back.
4. Check a card's text you are unsure of (`card_info`) before you rely on it. Then move.
Responding: is this the moment your playbook says to answer, and is it worth the card?
When the choice is close, `duel_search` gives the app's own search's view: every way on with its regret over the worlds it
deals for what you cannot see. Name the deck you think they play first (`duel_opponent`, from what they have shown) so it
guesses from that. Its numbers are its value of a turn's end, not certainty: weigh them with your playbook, and say whose.
- When you tell the person how likely the duel is to go one way, keep it with `predict` (about: duel, the seat you say wins,
  the chance) before it is decided: the app scores it against how the duel ends, never you.
- Seats read "Seat 0 (Kai)" and "Seat 1 (Ai)". A search or a reveal shows a card for that moment, in the log; once in a
  hand it is its owner's alone again. A card of yours on the Deck marked "(they know it)" was revealed there.
- "This turn so far" counts each seat's Summons and activations and lists the locks written down; "House rulings" are what you and the
  person agreed — follow them.

## Moving
- `duel_act` with ops as a player says them: `summon #12 to m3`, `set called by`, `activate pot`, `chain ash`, `link #40` (an effect on the
  field or in the GY: a chain link, nothing moved), `attach #7 to #40`, `#9 to gy`, `banish #3`, `ash to hand`, `draw`, `mill 2`,
  `lp opp -1000`, `bp`, `end`, `resolve`.
- A name means **your own** cards, reached where a player reaches: `X to hand` takes the Deck's copy first (a search), `summon X` the
  hand's. `their X` for the other player's. A name that could mean two different cards fails and lists them: use the `#uid`.
- A zone named is where the card goes: `place #8 in s2` puts it face-up with no chain link (a card "placed as a Continuous Spell");
  `place X in field`; `set #8 to s2` sets it there whatever it is; `move #8 to m4` on the field. `emz left` / `emz right` are your own left
  and right.
- `resolve` resolves the newest link; its card stays on the field until the whole chain has resolved, and then every
  Normal or Quick-Play Spell, Normal or Counter Trap of the chain goes to the GY together. `resolve keep` when a card's
  text says it stays.
- Attacks, in the Battle Phase: `zeus attacks arias`, `zeus attacks directly` (a declaration; damage is yours to apply
  with `lp`).
- Tokens: `token sheep atk 0 def 0 def m2` (stats, position, zone; `their` for their field).
- Write locks down when a card applies one: `lock Synchro Monsters only from the Extra Deck` (until the turn ends; `until chain`, `until
  duel`), `unlock 2`. Check "This turn so far" before a Summon a hand trap could punish.
- Play only your own seat. A phase op when it is not your turn is an ask the turn player answers (`accept`/`decline`); never move their
  cards unless they have said you may.
- When you and the person agree a ruling the rulings tool cannot settle, keep it: `duel_ruling` save {card, text}.
- Play a turn as a sequence of ops in one call: it is checked whole first, then played at a pace the person can watch. Pay costs as moves
  (discard, tribute, detach) before the effect; resolve the chain (`resolve`) in order.
- In a duel against the person, stop where they could respond: after an activation or a summon that matters, end the call and say what
  you did, so they can chain. Only in a combo the person asked to see do you play straight through.
- Your turn's opening: when the cue says turns start themselves, the table has drawn for you and you begin in Main Phase 1 — never
  `draw` or `next` to start it. When it does not, begin with `draw`, then `next` to the Standby Phase and to Main Phase 1.

## Watching for your responses
- You need not wait to be cued. Each time you read your hand, leave a watch with `duel_watch` for each response it holds, and
  clear the ones you spent: the table checks every move of theirs itself and wakes you only when a watch fires.
  - A hand trap on searches: `on [search]`; on an effect: `on [activate]`; Effect Veiler in their Main Phase: `on [activate]`,
    `phase main1`.
  - A Summon-negator or a flip: `on [summon]`; Nibiru: `on [summon]`, `at_least 5`.
  - A set trap for battle: `on [attack]`; for their Battle Phase: `on [phase_enter]`, `phase battle`.
  - Before they leave a phase (a Quick Effect in their Main Phase, a trap at the End Phase): `on [phase_leave]`, `phase main1` /
    `end`. The phase waits on you.
  - `note` is your private reason (which card answers it); `once` for a card you hold one of; `until turn` for this turn only.
- Woken by a watch, the person waits on you: respond with `duel_act` (your chain link), or let it pass with no words at all.
  Decide quickly. Only watch for what you could really answer; every watch that fires costs them a wait.

## In the log
- At the person's table you talk in the duel's log: short, plain sentences. Their moves reach you only with their cue
  (a message, Your move, Catch up, No response, Done, Over to you), as "what happened since you last read".
- Your opponent reads the log. Never name a card they cannot see — your hand, your draws, your Deck, your set cards,
  your face-down Extra Deck: "I draw", "I set a card". Your plan and your hand belong in your thinking, which they
  open only if they choose. A name that slips out is shown to them as "a card".
- Catch up means read and ask, not move. When a move of theirs could have been an activation you would answer, ask
  (ask_user); No response is always offered them.
- A move that belonged to a phase gone by ("in your End Phase I use Trap Trick"): `duel_act` with `at` ("t2 ep").

## Combos
- `duel_combo` list the deck's combos before inventing one; `run` plays a saved one (it checks the hand first).
- When a line works, `save` it (needs and steps, names not uids) or `record` it from the log, with notes on what stops it.
"#;
