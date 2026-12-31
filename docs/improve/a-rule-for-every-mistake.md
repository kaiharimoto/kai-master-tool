# A rule for every mistake Ai makes (132)

kai, 28 December 2026: "Add the ability to add a lint rule every time it makes a mistake." What it is to do is in the red team's report
(`docs/AI-REDTEAM.md` on `claude/busy-planck-oqlrc2`, the blueprint's part 8). This page says how it is built. Rust alone; it joins after the switch.

| Piece | Where | State |
| --- | --- | --- |
| **The form**: a rule as data, its five kinds, when one counts, how two devices' copies join | `neue-core/src/ai/lint/`, `ai/rules/<deck>.json` | Built |
| **The refusal**: every door Ai writes through asks it | `KeepGates` (G14), `playbook_write`, `set_siding_plan`, the guide's writer, the deck's notes | Built |
| **The list** the person sees, with Off and Undo | Ai's brain, what it knows of a deck, *Rules*; `neue-pages/src/lint/by_hand.rs` | Built |
| ***Never again*** on what Ai wrote | Siding, on a plan as Ai saved it; the brain, on an entry; `neue-pages/src/ai/again.rs` | Built |
| **Ai fills in the form**, and code notices mistakes | `rule_draft`; the engine, the fact-check; `neue-core/src/ai/lint/notice.rs`, `neue-pages/src/lint/drafted.rs` | Built |
| **A reason asked for** after an undo, a No or *Not good* | 126's question tray asks it | After 126's form is read |
| **Asking first**: Ai asks before it changes a siding plan that exists, both side by side | 126's question tray holds the question | After 126's form is read |

## The form

- **A rule is what it says** (`rule::Says`): one of `never_move`, `not_true`, `needs_proof`, `not_source`, `never_words`, its cards and words, and its matchup
  and turn. Its id is a print of that, so the same rule is one rule whoever made it, on any device.
- **Everything Ai writes is held to it as one shape** (`claim::Claim`): an entry of the playbook, a siding plan, a passage. A door makes a claim of what it
  has, and asks `standing::judge`.
- **Whether a rule counts is worked out, never stored** (`standing::stands`). It has to refuse the mistake it came from, refuse nothing the app has proved, and
  refuse nothing the person said, unless they have said yes since. So a rule from another device, and one whose card changed its text, are tested where they are used.
- **Who it is from decides how it begins.** The person's correction and a proof count at once. What Ai only thinks watches: it marks what it would refuse.
- **It stops by itself** when what it refused is proved, or the person keeps or says it. A yes of theirs sets it going again, but not against a proof. A proof stops
  it for as long as the proof stands, asked anew each time: what is kept of one only tells why.
- **A run proves what it read and played** (`Claim::ran`): each step's card and the one verb its words name, and the board where it is cards and places alone. A step that says
  more is put in the app's words, and the rest of it is told, as a title, a body, a reason and a decision are, however plain its words. No run proves a phrase, so none
  stops `never_words`. A `needs_proof` rule excuses what the run proved and nothing beside it, but an entry's title that names no card.
- **What the person wrote in the playbook is a word against a rule, and what they said aloud is one only as a plain instruction** (`Kept::spoken`): a seminar tells what people
  think too. Neither is a ruling or a run, so `needs_proof` waits for none of it.
- **Undone is remembered**: the same rule is not made again but by the person.
- **What it refused is kept with it**, thirty at the most and all counted, whole where it is no longer than 12,000 characters, so that what it alone refused can go
  through the other checks when it is turned off.
- **A mistake that fits no form** is a reminder in the brief and refuses nothing. Three of one sort are a form that is wanting (`forms_wanting`).

## What was decided

- **The code is in `ai/lint/`**, not `ai/rules/`: that folder holds the rules of the game Ai is told. The file is `ai/rules/<deck>.json`, as given out.
- **A rule reads words, and in doubt refuses nothing.** A mistake put in other words gets past `not_true` and `never_words`. A card in running words is known by
  its whole printed name, and at each place the longest name is read: nothing said of "Fox Den" is said of "Fox". What a sentence says is said of the card named last
  before it (`not_true`). A sentence that names a card the rule does not is in doubt for `needs_proof`.
- **A plan is refused when it makes every move the rule names**, however many copies. *Never again* on a whole plan is therefore about those cards together, and
  naming one card is the stronger rule.
- **A plan that does not say its turn is held to a rule for either turn.** Words that do not say their matchup are held to no rule of a matchup.
- **How the person talks is no word against `never_words`**: they say "the loop" and want another word in the guide.
- **A rule is of every deck by itself only when it quotes the card's text**, else when the person says so. Those are in `ai/rules/every-deck.json`.
- **The banlist tests no rule**: none of the five forms says anything of it.
- **A later version's rules are handed on whole** and refuse nothing here. So a form is never narrowed by a new field: it gets a new name.
- **The last Kotlin app** carries the file and does not know it. No rule is lost by that: a device that only carries the file changes nothing in it, so the next
  sync by this app joins both. What can lose one is an older backup put back on that device.
- **Forget everything** empties the rules too, and a copied deck takes them along.

## The refusal

- **A door asks the rules last**, once every other check lets a thing through. So what a rule refuses, it alone refused, and that can come back when it is off.
- **What is refused is said with the rule's own sentence**, and nothing else is lost with it: of several entries written together only the refused one is left out.
- **What is left of a call goes through every other check again** once a rule has taken an entry out, until nothing is refused: its twin, passed over before, was read by none.
- **The guide's front and the chapters it plans** are asked too, what is new of them alone. How the guide is to be written is told to Ai, and is no part of it.
- **A unit's draft keeps the ruling it looked up**, so a rule made since that asks for one is held to that.
- **Rules that cannot be read let nothing of Ai's be written.** The file is left as it is, and a draft of Heavy Swarm's waits.
- **What the person says in the conversation that writes stops a rule** only where it is a plain instruction to make that very siding move: a sentence that begins with it,
  in a message that says nothing of wrong, never, why or told. The stop is written at once, and they are told of it. Nothing they say stops `not_true` or `needs_proof`, for it is most often said of Ai's repeating the mistake, and Off is one press away. Their own Keep of a draft that only a rule refused stops it
  too; the operator's Keep does not.
- **Who says what of a claim**: whether a ruling was looked up is read off what the app's own tool answered, and whether a run stands behind it off the entry's check
  or the draft's own runs. Nothing in a tool's input sets either.
- **Whoever writes for a deck is told its rules** before it begins, thirty at most, the ones that refused most first.

## The list

- **It stands in Ai's brain**, over what is known of a deck, on the desk and the phone alike: what wants the person first, then what refuses, then what does nothing.
  A deck that has rules and nothing else known of it is in the list of decks too.
- **Each rule says** its sentence, where it is from, how often it refused, the person's words about it, and why it waits or stopped. A yes is offered only where it would
  set the rule going.
- **Off, and Take away (the Undo of the plan), give back what the rule alone refused**, through every other check of its door. Nothing that comes back takes the place of anything: an entry is added,
  a plan goes in where none stands, a chapter where there is none. The rest is listed with why.
- **What an agent or a study wrote waits for the person's press on it**, since it may rest on words from outside the app. That press is their Keep.
- **A number that was proved in the conversation it came from** needs its proof anew, so such an entry may be refused as it comes back, and that is said.
- **The person alone sets a rule's hand.** A test reads the sources: no tool, no action and nothing of the operator's names it.

## Never again

- **The person says what was wrong**, and the narrowest is offered first: one card, against this deck, on this turn. The whole exchange, everyone and both turns are a
  press away. Of an entry: something it says of a card, a card whose claims need proof, a source, or a phrase.
- **A plan is known for Ai's while it stands as Ai saved it.** The rules file keeps a print of each plan Ai saved, so nothing is added to the siding of a deck. A plan the
  person changed is theirs, and has nothing to press.
- **What is written already stays** until the person changes it: a rule only refuses.
- **Sided so by hand, a rule against it stops at once**, and a note says which. Only what that change brought in counts, so a card taken back stops nothing.
- **A rule that waits says so as it is made**, and why: the person's earlier words are against it, or a run is.

## Drafted by Ai, and noticed by the app

- **Neither decides.** A rule Ai drafts (`rule_draft`) and one the app makes of what it noticed (`noticed`) both only watch until the person's yes. So does one whose
  maker this version does not know. What Ai gives sets no yes, no hand and not whose the rule is: the tool takes no such field, and a test reads its source.
- **The mistake has to be there and Ai's**: an entry of the playbook that is not the person's word, a siding plan as Ai saved it, or Ai's own words in this
  conversation, letter for letter. The person's words beside it are kept only where they wrote them in this conversation, by the whole sentence.
- **Only the conversation on the panel drafts.** An agent, a study, a crew's root and Claude at the desk say the mistake in their report. Nor does a session whose
  answers are held out from what Ai learns.
- **What the app notices, and the one rule it makes of it:**

| What happened | The rule |
| --- | --- |
| The engine searched every way of a line of Ai's that had stood for a day, and none made it | What is said of exactly that line's cards together needs a run |
| The check of an answer found a claim wrong that begins with one card and says one thing of it, with no number | That is not true of the card |

- **A disproof is no proof of the rule.** The run shows that one line cannot be played, and the check is a model's. So neither rule counts by itself, as the blueprint
  has it for a proof: this is the smaller choice, and critic A's to judge.
- **What is mended in the sitting it was written in made no mistake**, and nothing is made of a line the person gave, of a deck that changed meanwhile, or of the exam.
- **Whoever has less to say changes nothing of a rule.** Ai's draft of a rule the person made adds its mistake, and never its quote; it pushes none of theirs out.
- **Twenty rules at most wait for a first look**, and ten reminders of Ai's own stand. A reminder is told to whoever writes with no yes before it, so none is taken from a
  conversation that read from outside the app.
- **Mended with it:** what a rule refused of a crew's root came back by itself when the rule was turned off, though the root had read from outside or its writes wait for
  a Keep. It waits for the person's press now, as an agent's does.
- **Not here:** which rules are new and which stopped, for a morning report. The app has none yet; the list says both.

## A line run before it is written

A rule may want a run of the engine behind what is said of a card, and `playbook_check` runs only what is written. So `playbook_write` takes `run: true`, with `op` add and update and for lines
alone: each is laid as it will stand, run as `playbook_check` runs a written one, and written with the check on it only where its run passes.

- **It is on `playbook_write` and not on `playbook_check`.** A crew's profile never blocks `playbook_check`, and its review never shows it, for all it can write is a proof. The claims, the
  tiers, the profile and *Taint means Keep* hold for a line written so with nothing new.
- **What no run could mend is asked before one**: a number, siding that cannot be played, a repeat, and any rule that would refuse it with a run behind it too. All of it is asked again after.
- **The check is of the very line that is written**: the playbook and the deck are read again after the run, and where the line, laid on them anew, is not the one that was run, nothing is written.
- **Of several, those that pass are written**, and each of the others is said with how far it got. Stopped or out of time is no pass. The bounds are `playbook_check`'s: how many lines, how long, and not while the Mapper runs.
- **What the person writes during a run is theirs** in a crew's review: the picture of what stood is taken as the line is written, not as the call began (`Reply::Writes`). The same mends
  `playbook_check` of an agent's, which had it wrong before.
- **The refusal says so** where a run is all that a line lacks, and only there. Words beside the moves are never proved by a run.
- **Put back from the list** after a rule is turned off, a call that was to be run first is not written: nobody is there to run it, and the person is told.
- **A Heavy Swarm unit** drafts first and checks by the id, as before.
- **What a run proves is the steps and the end board**, and that is what is called verified wherever an entry is given out: to Ai, at the table, in the words beside the playbook and on the
  brain's page. What is written beside them (why, through, weak to, the body, a step's result) follows under *Told, and not run*. Nothing is refused for it.
- **One line is one entry.** The same needs, steps, board and turn under another title are refused as a second entry, and the answer says which holds them. An update that would make an entry
  another's line is refused the same way. A line the Mapper proved, taught where an entry has it already, puts its proof and its source on that entry.

Held by `neue-pages/tests/mapper_runs.rs` (three tests) and `tests/lint.rs`.

## Known, and not mended

- **"Paper Kite, unlike Lantern Fox, can be used twice"** is refused by a rule on Lantern Fox: the card named last is taken. The refusal says which rule, and it can be put another way.
