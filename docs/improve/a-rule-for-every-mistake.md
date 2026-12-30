# A rule for every mistake Ai makes (132)

kai, 28 December 2026: "Add the ability to add a lint rule every time it makes a mistake." What it is to do is in the red team's report
(`docs/AI-REDTEAM.md` on `claude/busy-planck-oqlrc2`, the blueprint's part 8). This page says how it is built. Rust alone; it joins after the switch.

| Piece | Where | State |
| --- | --- | --- |
| **The form**: a rule as data, its five kinds, when one counts, how two devices' copies join | `neue-core/src/ai/lint/`, `ai/rules/<deck>.json` | Built |
| **The refusal**: every door Ai writes through asks it | `KeepGates`, `playbook_write`, `set_siding_plan`, the guide's writer | Next |
| **The list** the person sees, with Off and Undo, and *Never again* on what Ai wrote | desk and phone | After it |
| **Asking first**: Ai asks before it changes a siding plan that exists, both side by side | 126's question tray holds the question | After 126's form is read |

## The form

- **A rule is what it says** (`rule::Says`): one of `never_move`, `not_true`, `needs_proof`, `not_source`, `never_words`, its cards and words, and its matchup
  and turn. Its id is a print of that, so the same rule is one rule whoever made it, on any device.
- **Everything Ai writes is held to it as one shape** (`claim::Claim`): an entry of the playbook, a siding plan, a passage. A door makes a claim of what it
  has, and asks `standing::judge`.
- **Whether a rule counts is worked out, never stored** (`standing::stands`). It has to refuse the mistake it came from, refuse nothing the app has proved, and
  refuse nothing the person said, unless they have said yes since. So a rule from another device, and one whose card changed its text, are tested where they are used.
- **Who it is from decides how it begins.** The person's correction and a proof count at once. What Ai only thinks watches: it marks what it would refuse.
- **It stops by itself** (`standing::right`) when what it refused is proved, or the person keeps or says it. A yes of theirs sets it going again, but not against a
  proof.
- **Undone is remembered**: the same rule is not made again but by the person.
- **What it refused is kept with it**, thirty at the most and all counted, whole where it is no longer than 12,000 characters, so that what it alone refused can go
  through the other checks when it is turned off.
- **A mistake that fits no form** is a reminder in the brief and refuses nothing. Three of one sort are a form that is wanting (`forms_wanting`).

## What was decided

- **The code is in `ai/lint/`**, not `ai/rules/`: that folder holds the rules of the game Ai is told. The file is `ai/rules/<deck>.json`, as given out.
- **A rule reads words, and in doubt refuses nothing.** A mistake put in other words gets past `not_true` and `never_words`. A card in running words is known by
  its whole printed name.
- **A plan is refused when it makes every move the rule names**, however many copies. *Never again* on a whole plan is therefore about those cards together, and
  naming one card is the stronger rule.
- **A plan that does not say its turn is held to a rule for either turn.** Words that do not say their matchup are held to no rule of a matchup.
- **How the person talks is no word against `never_words`**: they say "the loop" and want another word in the guide.
- **A rule is of every deck by itself only when it quotes the card's text**, else when the person says so. Those are in `ai/rules/every-deck.json`.
- **The banlist tests no rule**: none of the five forms says anything of it.
- **A later version's rules are handed on whole** and refuse nothing here. So a form is never narrowed by a new field: it gets a new name.
- **The last Kotlin app** carries the file and does not know it. Where two devices changed it, that app keeps the newer one whole, so a rule can be lost if a
  sync by it falls between two changes. After the way back is closed that cannot happen.
- **Forget everything** empties the rules too, and a copied deck takes them along.
