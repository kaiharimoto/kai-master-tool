# A Claude who has never seen Neue (B1766 to B1771, B1800)

The operator's tools are written by those who know the app. Here somebody took the list of tools and their words, and nothing else, and did ten things
that kai would ask for, on a made-up home with a model that answers from a script: `tools/rewrite/operator-stranger.py`.

**What the count is worth.** The first play was a stranger's: 34 calls, 15 of them refused, and two of the ten things could not be done at all. The
last one, 22 calls with 2 refused, was played by the same hand, who knew by then what to look for. It shows that the way is there and is said, not
how soon another would find it. No real Claude was asked: that costs money, and is kai's to allow.

| Asked | Before | First wrong call, and the word that sent there | After |
| --- | --- | --- | --- |
| How was last night, and why did it stop | 5 calls | `desk_digest`: "Read it first at each check-in". Four tools called themselves the first | 2: `desk_report`, `desk_runs` with the id |
| Keep what is good of it | 3, the number guessed | `undo` of what was kept: nothing said what 1 was, nor that it is decided once | 3: a Keep is refused until Ai's message and the write are read, which the refusal now says at once |
| Start tonight's crew with a budget | 3, and a night of the wrong length began | `"dollars": 5`, dropped in silence | 2: open the deck, start |
| Why a deck is not legal | never found | `deck_legality`, `check_legality`: "Ai's catalogue", shown nowhere | 2: `list_decks`, `validate_deck` |
| Put a siding plan right, and take it back | never found | `siding_plan`, `set_siding` | 4. What stands is not written over, its own plan neither: the owner is asked |
| A lesson's lines | not tried | `course_search` with another deck in view: "No course has been studied for it", and not that another deck has one (B1844) | 2, once the deck is named: `course_search`, `course_open` |
| A crash's cause | 1, with no crash there | | 2 |
| A deck from a text | 2 | `import_deck` with nothing: "Missing text", and no word of what text | 1 |
| The guide ready for the site | 2, and no word of the site | `reader_guide` with nothing | 1 to be told how; 4 wrote a chapter in the second play |
| Update the app | 1 | | 1 |

The list of Ai's tools is one call more, once.

## What was mended

- **B1766.** An argument that a tool does not know is refused, and named with those it takes, before anything is begun: one rule over the list, also
  inside an object whose fields are named. 1.90.3 and the Kotlin app drop it in silence. No argument was ever taken away, so an older list of tools
  still fits. A budget in money is answered with the minutes.
- **B1767.** `desk_ai_tool` tells of Ai's tools with `about`: all of them with a line each, or one with what it takes. It runs nothing, and is open while
  Ai is off or a message waits. A wrong name is answered with the three nearest, a call that lacks something with the tool's input.
- **B1768.** A start says which deck, which clock, that no sum in dollars is set, and what ends it. Its words say each preset's minutes.
- **B1769.** A crew's own end stands among the last ends, with why. `desk_runs` lists what it wrote by the numbers that keep and undo take, and says which
  wait and which only stand.
- **B1770.** A Keep and an Undo say what they were of. A stop of what had ended says so. The refusal that hands over Ai's message told a Keep to try again,
  which was refused once more: it says both things at once now.
- **B1771.** The instructions begin with what the owner asks, and each question has its one tool.
- **B1800.** An undo of Claude's was written down with nobody's name, and so read as the owner's own no, held for thirty days. It has Claude's name and its
  reason now. What was written before stays as it is.

## The morning after: does every place say the same

Claude read what the night did, found one line wrong and undid it with a reason.

| Place | That it is gone | Whose | Why |
| --- | --- | --- | --- |
| `desk_runs`, `desk_decisions` | yes | Claude | yes |
| `desk_digest` | yes, counted | Claude | no |
| The morning report, which kai reads | yes, "Taken back" | **no** | **no** |
| The panel, where kai asks Ai | **no**: `playbook_search` finds nothing, and no tool of Ai's tells what was undone | no | no |
| The crew's review in the panel | it is in the list no more | no | no |

Left as they are, for whoever has those files:

- The report's line has no place for whose hand it was, and it is stored and synced: a field more, with a default. `CrewWrite::by_claude` and
  `claudes_reason` tell both.
- B1706 (what the owner turned down, told to Ai) is not on this branch. Where it is joined, an undo for which `by_claude` is true is not the owner's no.
  Older undos of Claude's name nobody, and cannot be told from the owner's.
- What the app had kept by itself and Claude undid keeps the words "it was taken back", with no name: an older build goes by exactly those to stop
  keeping more by itself.

## Found and not mended

- `one_line::quoted` takes apostrophes and commas out of a name ("the decks lines"). It is so on purpose: no name may close its own quotation.
- `import_deck` with the text "x" makes a deck of one guessed card.
- A goal is "given up at 0 of 0 proven" when it was set with nothing that proves it.
