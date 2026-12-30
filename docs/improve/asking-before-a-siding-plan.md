# Asking before a siding plan is changed (132, kai's third answer)

Ai asks before it changes a siding plan that already exists, and shows both plans side by side. **Built on
30 December, by the form critic A passed with what they asked for written in; and critic A said yes to the build.** It stands on 126's question tray as reviewer B passed it (`9db699dd80` on `rust-work/r67c`), as one more kind of change in `tray/deeds.rs`, and adds no field to it, to the
webs or to a deck.

## When it asks

- **Where a plan stands for that matchup and turn**, with moves or a reason in it, and what Ai writes is another. It does not matter whose the plan is: kai said
  one that exists. A plan with nothing in it over one that stands is a change too, and is asked. The same plan again is nothing to ask. Where none stands, it is written as
  today.
- **After every other check.** A plan that cannot be played, or that a rule of the deck refuses, is refused as today and never becomes a question.
- **Whoever writes**: the conversation, an agent, a study, and Claude at the desk. What they read outside the app stands with the question, as the tray does for any.
- **Nothing is written** while it waits. Ai is told that it is held, and goes on.

## What the question holds

| Of the tray's `Deed` | For a siding plan |
| --- | --- |
| `kind` | `siding` |
| `of` | the matchup's own id and the turn |
| `data` | the plan Ai wants, whole: each card that goes out and comes in, a copy each, and the reason |
| `was` | the plan that stands, whole, in the same form |
| `key` | three parts: the print of the moves, whatever order they are in (where only the reason differs, of its words); the print of the plan that stands in the deck as it was asked of; and how many yeses to those two were tried already, done or failed |
| `deck` | the deck's print as it was asked |

- **What the person reads is made by code from `data` and `was`**: the deck across, the turn, the plan now and the plan Ai wants, each with its counts and its reason.
  It is a `Reading` (`questions/reading.rs`): the app's words are fixed in its source, and a reason is one line inside quotation marks, as the matchup's name is, for whoever wrote either could
  else go on in the app's voice. Ai's own words stand apart from it, as Ai's.
- **Siding says so too**: over a plan that a question waits on stands *Ai asks to change this · See both*, which opens that question and no other.

## What an answer does

- **A yes counts for what was shown**: the plan that stands has to be `was`, the deck as it was asked, and `key` worked out again from `data`. Anything else
  changes nothing and says which it was. The other checks and the deck's rules are asked again too, for a rule may be newer than the question.
- **It is done once, where it was pressed**, through the way a plan is saved today. The plan is then known for Ai's, so *Never again* stands on it.
- **What it replaced is kept**: `was` stays with the question. Taken back, the old plan is put in its place whole, moves and reason, where the plan is still the one
  the yes made. Where the person has changed it since, theirs stands, and it says so.
- **A no is to the moves, whatever stands**: the first part of the key alone. The same moves in another order, with another reason or over another plan are not asked
  again, and Ai is told that it is refused, with the person's no and their words, never that it is held. A no makes no rule by itself. *Never again* is
  offered beside it, so that a rule is the person's own press.
- **A yes is spent once it is tried**, whether it was done or could not be. A yes that failed, for a card of the deck was changed or the plan or a rule moved, answers nothing: Ai asks
  anew, over what stands then. Until it is tried Ai is told that the plan is not changed yet, and why where it failed. The same moves wanted over another plan, or over the same one when the person has gone back to it by hand, are a new question: the
  tray takes two changes for one by their key, and the second and third parts of it are others then. Until it is answered the person's own plan stands.
- **Several plans for one matchup and turn are a question each.** Once the plan or the deck moves, by a yes or by the person's hand, the others can only fail: they are dropped by
  code, which says why. A newer one of the same conversation takes the older one's place in the same way.
- **Taken back, the old plan is known for whose it was**: where it was Ai's, *Never again* stands on it again.
- **The app closing between the change and its record**: a plan that already stands as Ai wanted it is named as made, and can be taken back.

## What was decided

- **No way round it by words in the conversation.** "Change it to this" is still held, and the person presses yes. kai asked to be shown both, and code cannot tell
  what a sentence of theirs covers.
- **A crew's change to a plan that exists had no record to undo.** With this it is never made by the crew at all.
- **Turning a rule off** puts nothing over a plan that stands, as today, and asks no question either.
- **The last Kotlin app** knows no tray and does not ask. Nothing is added there.

## Where it is

`neue-core/src/ai/questions/siding.rs` holds the change, its key, the look-up of a no and what is dropped (`tests/questions.rs`). `neue-pages/src/tray/siding.rs` asks, does and
undoes, as one more row of `deeds::KINDS`; `tools/webs.rs`'s `set_plan` calls it after every other check, and it is the only tool that writes a plan. `tests/siding_questions.rs` plays it
through the window. A no that came by a sync is found because the look-up reads the file as it is, and never what the window holds.

**A question two runs want keeps the first one's words.** Where a second conversation wants the same moves, the plan the person is shown gives the first one's reason. Who thinks again takes back
what they asked first themselves, and nothing the other did.

## Done when

An agent's other plan for a matchup that has one leaves the old one standing and one question with both; the yes writes that plan and no other; a plan the person
changed meanwhile is not touched by it; the yes taken back gives the old plan whole; one that came by a sync changes nothing here; and a yes that
was done, a plan sided by hand since, and Ai's wanting the first again leave the person's own standing and one new question open. Each fails on today's line.
