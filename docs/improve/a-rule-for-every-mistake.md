# A rule for every mistake Ai makes (132)

kai, 28 December 2026: "Add the ability to add a lint rule every time it makes a mistake." What it is to do is in the red team's report
(`docs/AI-REDTEAM.md` on `claude/busy-planck-oqlrc2`, the blueprint's part 8). This page says how it is built. Rust alone; it joins after the switch.

| Piece | Where | State |
| --- | --- | --- |
| **The form**: a rule as data, its five kinds, when one counts, how two devices' copies join | `neue-core/src/ai/lint/`, `ai/rules/<deck>.json` | Built |
| **The refusal**: every door Ai writes through asks it | `KeepGates` (G14), `playbook_write`, `set_siding_plan`, the guide's writer, the deck's notes | Built |
| **The list** the person sees, with Off and Undo, and *Never again* on what Ai wrote | desk and phone | Next |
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
- **A run proves what it ran** (`Claim::ran`, the part `line_print` covers): the steps' cards and actions, the end board, a decision's situation and choice. The
  title, the reason, a step's result and the rest are held to the rules as any words are. No run proves a phrase, so none stops `never_words`.
- **Undone is remembered**: the same rule is not made again but by the person.
- **What it refused is kept with it**, thirty at the most and all counted, whole where it is no longer than 12,000 characters, so that what it alone refused can go
  through the other checks when it is turned off.
- **A mistake that fits no form** is a reminder in the brief and refuses nothing. Three of one sort are a form that is wanting (`forms_wanting`).

## What was decided

- **The code is in `ai/lint/`**, not `ai/rules/`: that folder holds the rules of the game Ai is told. The file is `ai/rules/<deck>.json`, as given out.
- **A rule reads words, and in doubt refuses nothing.** A mistake put in other words gets past `not_true` and `never_words`. A card in running words is known by
  its whole printed name, and at each place the longest name is read: nothing said of "Fox Den" is said of "Fox". A sentence that names a card the rule does not is in
  doubt too, for `not_true` and `needs_proof`.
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
- **Rules that cannot be read let nothing of Ai's be written.** The file is left as it is, and a draft of Heavy Swarm's waits.
- **What the person says in the conversation that writes stops a rule first**, but a question does not. Their own Keep of a draft that only a rule refused stops it
  too; the operator's Keep does not.
- **Who says what of a claim**: whether a ruling was looked up is read off what the app's own tool answered, and whether a run stands behind it off the entry's check
  or the draft's own runs. Nothing in a tool's input sets either.
- **Whoever writes for a deck is told its rules** before it begins, thirty at most, the ones that refused most first.
