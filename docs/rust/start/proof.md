# The pages, tried

Three small things were added on a branch that was thrown away, with only `CLAUDE.md` and `areas/` to go by and Kotlin's exporter taken out, as on
the day after the switch: a setting that syncs (Deck ages), a tool of Ai's that only reads (`deck_ages`), and a key with its palette row
(Ctrl Shift C, the decklist as text). Tried by the one who wrote the pages, so it finds what they leave out better than what they say badly.

**What went right at the first try**: all three were written, built and worked by the steps as they stood. `neue-core`'s `sync` and `ai_tools`,
and `neue-pages`' `tools_law`, `window_ways` and `decks` passed without a second look.

## Where the pages left one guessing

| Where | What was missing | Now |
| --- | --- | --- |
| Kept answers | `--write` did not exist: once Kotlin's exporter goes, no answer could be changed | Built (`neue-parity/src/rewrite.rs`) |
| Kept answers | Hundreds of changed lines, and no way to tell whether they were meant | `--write` says each kind of change once, with its count |
| Which lanes | The pages named some, and missed `crew-claims`, `desk-menu-bar`, `sync-items`, `stored-schema` | Run all, then write the ones named. The areas say what to expect |
| Where in a list | A key in the middle of `ALL` moved 581 answers in place of 93; a tool in the middle 137 in place of 7 | New rows go at the end |
| `stored-docs` | 928 answers moved by one setting, each a sum: nothing to read | Said, and in [switch](switch.md) to be mended while Kotlin can still write the words |
| A case of one's own | How to ask a lane something new | `"expect":null` |
| Setting | Two lists in `--test settings` take the row, not one | Both named |
| Setting, key | A picture moves (`settings_shots`, `frame`) and nothing can draw the new one | **Open**: a writer, in [switch](switch.md) |
| Tool, setting | Four conversations in `--test tools` move (`agent_roles`, `context_status` twice, `get_settings`) | Said. **Open**: the same |
| Tests to run | "The tests of the crates you touched" takes tens of minutes in `neue-pages` and `neue-lanes` | The area's page names them |
