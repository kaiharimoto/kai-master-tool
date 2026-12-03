# Seminar (`ai/seminars/<deck>/<id>.json`)

A seminar is the person recording themselves teaching a deck: the builder while they explain their card choices, the Duel
page while they play test hands. What is kept is text, never video: what they did, in words, and what they said, transcribed,
each on the seminar's own clock so the two can be matched. Ai reads it a part at a time to learn the deck.

**The truth:** `core/ai/seminar/Seminar.kt` (the shape), `SeminarCodec` (reading and writing), `SeminarLog` (how events are
appended and coalesced), `SeminarTimeline` (the text Ai reads). **Held by:** `SeminarTest`, `OldDataTest`.

## Where it lives

| What | Path | Synced | Backed up | Deleted with |
|---|---|---|---|---|
| The timeline | `<data>/ai/seminars/<deck>/<id>.json` | yes (newer wins; one device writes each) | yes | its deck (`DeckLearning.folders`), or by the person |
| Its sound | `<data>/seminar-audio/<deck>/<id>.wav` | never (`InboundPath.DEVICE_FOLDERS`) | never | its seminar, or by the person on its own |

`<deck>` and `<id>` are made safe (`AiMemory.safeId`). An id is `s` and the time it began (`s1764720000000`).

The sound is a 16 kHz, mono, 16-bit PCM WAV, which is what Whisper reads, so a seminar can be transcribed again with a
better model. It is kept only on the computer that recorded it.

## The document

One JSON object. Every field has a default, so a missing one reads as that.

| Field | Type | Meaning |
|---|---|---|
| `version` | int | 1 |
| `id` | string | Its id; a file without one is not a seminar |
| `title` | string | The person's own name for it, `""` until given |
| `deck`, `deckName`, `deckPrint` | string | The deck taught, as it stood when recording began (its print is `Ledger.fingerprint`) |
| `startedAt` | ms | When it began, on the machine's clock |
| `durationMs` | ms | How long it ran on its own clock; pauses are not counted |
| `pauses` | `[{at, forMs}]` | Each pause: when on the seminar's clock, how long on the machine's |
| `events` | `[{at, kind, words, refs}]` | What the person did (below) |
| `speech` | `[{from, to, text}]` | What they said, with when it began and ended on the seminar's clock |
| `transcription` | `{state, upToMs, model, language, at}` | `none`, `partial` or `done`; how far into the sound it has read |
| `dropped` | int | Events left out once the log was full (20,000) |
| `soundFrom` | ms | Where on the seminar's clock its sound begins: a segment at *t* in the sound was said at `soundFrom` + *t* (0 when absent) |

### Events

`at` is milliseconds on the seminar's clock; `words` is what the screen would say; `refs` points at things by id.

| `kind` | When | `refs` |
|---|---|---|
| `page` | The page changed | |
| `deck-opened` | Another deck was opened in the builder while it recorded | `where` (the deck's id) |
| `deck-edit` | A card's copies in a section changed; a burst within 5 s is one entry, "+3 Ash Blossom to Main (now 3)"; a card tried and taken straight back is kept as a trace, "Ash Blossom tried in Main, taken back (now 2)" (`before` = `after`) | `card` (passcode), `section`, `before`, `after`, `peak` (the most copies the burst reached) |
| `card-opened`, `card-selected` | A card opened large or selected, so "this card" can be resolved | `card`, `where` |
| `groups` | The groups changed | |
| `duel-new` | A new duel was dealt, the decks named in its words (never its seed: that is the duel's secret) | |
| `opening-hand` | The opening hand, as the person's seat sees it | |
| `duel-move` | A move, in the duel log's words, through the person's own view (nothing hidden is named) | |
| `duel-note` | A note written in the duel's log | |
| `replay` | The duel's replay id, so it opens again | `replay` |
| `mark` | The person pressed Mark: "this matters" | |
| `pause`, `resume` | The recording paused or went on; a `pause` saying "The app closed here" ends a seminar the app was closed on | |

A reader passes over a kind it does not know and shows its words as a note.

### As text

The timeline Ai reads merges both, one line each in time order, speech first at the same moment:
`[00:05–00:12] You: "…"` (a line of speech, from its start to its end) and `[00:06] Builder · +1 Ash Blossom to Main (now 3)`.
Speech is kept as Whisper wrote it, trimmed, and nothing else.

## The rules it keeps

- An older build reads a newer seminar: unknown keys are ignored and a missing field is its default.
- Its sound never leaves the device; its text travels and is backed up like the rest of Ai's folder.
- Nothing hidden at the table is named: duel moves are written from the person's own seat's view.
