# How the guide reads — the book's part of the style

kai, 2026-12-08: the writing must not "feel overtly ai generated, it should be eloquent and reading flow/rhythm should not
be monotonous or bore the user", and "this writing style should probably be a part of the harness as well".

The shared defaults live in `core/ai/style/WritingStyle`. Each book can add private preferences for tone, point of view
and phrasing. `BookStyle.forProse(book)` combines the shared defaults with the current book’s preferences. The write
and refactor runs read the same preferences, including after context compaction.

### Editing with an agent

Use [Review Center](REVIEW.md) for passages needing evidence. Read the pending queue and the original
chapter before editing. Preserve the distinction between a recorded game, a reconstruction and a
constructed example. Do not invent the pilot's experience or treat a flagged passage as its own proof.
The author controls review decisions and the public methodology.

Read `desk_guide` for the selected deck or `reader_guide` with `action="outline"` before editing. Apply the latest
`writing_style` throughout new and revised passages. Keep the reader and opponent distinct. Preserve card names,
quotes and evidence. Examples illustrate phrasing only. Never publish these instructions or use them as sources.

To change the style on request, open the intended deck and call `reader_guide` (through `desk_ai_tool` for Claude).

```json
{"action":"set_front","writing_style":"Write from the pilot’s perspective. Refer to my opponent as they. Keep the tone friendly."}
```

Omitting the field preserves it. An empty string restores the defaults. Each guide keeps the complete preference,
including text saved beyond the previous 2,000-character cutoff. The app includes the entire preference in its
writing prompts. The model's context window still applies.

When a tool response cannot fit the full preference, the outline or final prose page points to a separate read.
With the intended deck open, call `reader_guide` through `desk_ai_tool` for Claude.

```json
{"action":"outline","for":"writing_style","from":0}
```

Concatenate the decoded `chunk` strings in order without separators. Pass each `next_from` back unchanged as
`from` until it is absent. Read all pages before editing. These private examples guide phrasing only.

The private `writingStyle` field syncs with the book and stays out of shared exports, search and the card index.
Saving a style leaves existing prose and chapter review dates alone. Use a prose pass to apply it to an existing chapter.

### Reviewing one chapter

Open **Guide → Update** and choose the chapter writing pass. Check the selected chapter, add an optional direction
for this pass and choose **Draft changes**. The dialog identifies the active model and number of requests. The model
receives prose from that chapter, the shared and guide-specific style, and the direction. It has no editing tools.

Compare **Before** and **After** for each proposed passage. Check factual meaning, names and short forms yourself.
Turn off changes you want to skip, then choose **Apply selected** to save the rest together. **Discard** drops the
proposal. When assisting someone, leave this decision to them unless they have explicitly approved the edits.
Only accepted edits enter the book and sync. If the chapter changed elsewhere during review, rerun the pass.

The pass leaves headings, sources, computed values and chapter review status alone. It rejects changes to numerals
and explicit `[[links]]`. Use the regular text editor for factual corrections.

## 1. The register

A chapter reads like a good textbook: it states a thing, shows why, and says what follows for the player. Each paragraph
has one job, and its first sentence says what that job is. The argument is carried by the blocks — a `claim` names its
mechanism, its evidence and its consequence; a `choice` gives a card's count and the reason for that count — and the prose
around them connects one to the next. It never repeats them.

Length is welcome when it teaches (kai: "don't be afraid of lengthy prose as long as the material isn't wasteful of time").
A sentence that could be cut without the reader losing anything is cut. `BookWriter` refuses a chapter that is thin and
never one that is merely short.

### Deck list captions

Start a new deck chapter with the [overview and grouped list](FORMAT.md#deck-overview-and-groups). Read the open
deck, the guide's roles and the author's notes first. Give each group one sentence explaining a decision the
cards make possible. For a group that needs a partner, name the pairing and what it unlocks. For a payoff,
explain when it matters. Save individual ratios and exceptions for later. Leave unsupported claims out.

Before publishing, check the active group set's labels in the builder or with `get_deck`. The overview shows the
saved names on coloured tabs, including any shorthand intended only for testing. Check the export against the
author's intended group set. Without assignments, leave the overview flat.

Use the exact guide role names from the `reader_guide` outline as keys in `captions`, plus `Extra Deck` and `Side Deck`
when present. Follow the same [card naming rules](#guide-names) as in prose. When editing an existing list,
read the whole block first and keep its ID and other settings. A role rename needs the matching caption key
changed too. Recheck the sentences against the new list after a deck edit.

### Guide names

Use the printed name in card fields and `[[Printed Name]]` in prose, including cards outside the deck. Short forms
and archetype names stay in plain text. Check the entire guide for other meanings before teaching the reader a
short form. If two cards share a nickname, it also names an archetype, or it occurs as ordinary prose, spell out
the intended names instead. Never infer an alias from a prefix or a fuzzy match.

Read the index with `reader_guide` and `{"action":"outline","for":"names"}`. For a large result, join each
`chunk` in order, supplying `next_from` as `from` until the last page. Use `set_front` to patch the two objects.

- `archetypes` maps canonical names to concise descriptions supported by the guide's own text. Leave a description
  out when the guide provides no explanation. Recheck it after rewriting or removing a chapter.
- `card_aliases` maps each clear short form to a printed card name or a registered archetype name. Multiple short
  forms can share a target. Each short form points directly to that target. Keep the capitalization readers know.

For example, in a guide that teaches how to use Ash Blossom, the patch
`{"action":"set_front","card_aliases":{"Ash":"Ash Blossom & Joyous Spring"}}` registers the short form.
For a printed name that appears only as plain text, register the name as both key and value. A printed name
can only point to itself. Prefer `[[Card Name]]` in new prose so readers also see its inline image.
Unmentioned keys stay in place. To remove it, supply `{"action":"set_front","card_aliases":{"Ash":null}}`.
Remove or redirect dependent aliases in the same edit as an archetype removal. Check headings, labels, tables,
captions and body text after editing so every unambiguous mention still leads to the intended entry.

## 2. Figures, tables and equations

- **Use the margin to help readers recognise a card.** Set `representativeCard` on the `text` block that first
  explains the card, shows a new role or teaches an unfamiliar interaction. A signature starter or boss can
  identify a matchup. Keep the paragraph intact without adding a label or repeating the name for the picture.
  Skip passing mentions, nearby repeats and passages already illustrated by a callout, photo, diagram or table.
- **Illustrate a specific pair or odds row** with `mobileCards` when seeing the cards together helps identify
  the hand. Keep the row understandable without pictures. Leave generic totals and rows without verified card
  names unillustrated. Never substitute a different card for missing artwork.
- **Refer to a figure by its reference**, `[[#ref]]`, which the book numbers when it is drawn ("Figure 3.2"). Never "the
  chart below" or "as you can see": the page may break between them, and the slides put them on different screens.
- **A caption says what to read in the figure**, not what the figure is. "The bars fall fastest between one copy and two:
  the second copy buys more than the third" — not "A chart of the odds by copies".
- **An equation is numbered only when the text refers to it.** Write `[[#eq-name]]` where you lean on it; an equation
  nobody refers to stands unnumbered.
- **A stepper's frames each stand alone.** A frame that uses an equation names it by reference, so a reader who jumps to
  step three can still follow it.

## 3. Numbers

- A number in prose is one the deck's facts give (`reader_guide` facts), one a tool computed in the conversation, or one
  marked "(estimate)". The app refuses the rest.
- **Do not narrate a figure's numbers.** The chart shows them; the prose says what they mean. One number quoted to make a
  point is enough.
- Say a probability the way a player thinks of it when it helps ("a little over four hands in five"), and keep the exact
  figure beside it where the reader will check it.

## 4. Cards and terms

- In prose, write `[[its printed name]]` for each card. A nickname may follow in plain words outside the brackets.
- In a block's `card` field, use the printed name alone. Write headings and labels in sentence case. Leave the
  callout kind in its field and start the text with the point. The [renderer supplies the label](FORMAT.md#3-type).
- A defined term (`term` block) is linked at its first use in the chapter. Define a term once, where the reader first
  needs it, not in a list at the start.

## 5. The prose pass

After a chapter's facts are settled, Ai reads it back (`reader_guide` read_chapter, for "prose") and rewrites only how it
reads (`revise_prose`). `BookProse` holds everything else identical: every block in its place with its id, every number,
`[[card]]`, `[[#ref]]`, `[[^note]]`, quote and "(estimate)" as often as before, and every field that is not prose. A pass
that changes one is refused with what it changed. Each pass is one chapter, put before the person in the review: kept or
undone a chapter at a time.

The pass reports the chapter's style measures before and after (`BookStyle.report`, from `WritingStyle.measure`) with the
style's version. **They are reported, never gates**: whether a pass reads better is kai's pick, asked as "reads better"
apart from "teaches better".

### Before and after (the sample deck)

Before — every sentence the same length and shape, the point at the end:

> Labrynth plays a lot of traps. The traps are Normal Traps. The deck wants to set them every turn. Lady Labrynth sets
> one from the Deck when a Normal Trap leaves the field. This means the deck does not run out of traps.

After — the point first, the rhythm varied, the same facts and cards:

> The deck never runs out of traps. Each Normal Trap that leaves the field lets [[Lady Labrynth of the Silver Castle]]
> set another from the Deck, so a turn spent trapping pays for the next one.

Before — a figure narrated:

> As you can see in the chart below, the chance to open a card goes from 12.5% with one copy to 23.7% with two and 33.8%
> with three.

After — the figure read:

> Each copy adds a little less than the one before ([[#fig-copies]]), but not by much: the third still adds about ten
> points, which is why a card the deck must see runs three.

(The first pair is the sample's own claim, rewritten. The second pair's numbers are a forty-card deck's five-card hands:
one copy 5/40, two 1 − (35·34)/(40·39), three 1 − (35·34·33)/(40·39·38).)
