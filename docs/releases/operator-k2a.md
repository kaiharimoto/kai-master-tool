# Release notes fragment — Claude at your desk operates, K.2a (`claude/operator-k2`)

*Desktop and APK builds both carry the code; the server runs on the desktop only. `docs/phases/K.md` §2–§3, `NEUE.md` §4Ω.*

## New: Claude can work the app for you

While Claude at your desk is on, Claude can now act in the app as you would, not only read it. Your Claude app asks you
before each of these:

- press any of the app's keys or menu commands;
- use any of Ai's tools as you would;
- change a setting (the whole change is checked first, so a mistake changes nothing);
- start, stop or resume a crew, answer its questions, and Keep, Undo or Hold its work and Heavy Swarm's;
- leave you a note in the app ("Claude: …").

What Claude does is said as Claude's: a crew it started says so, a Heavy Swarm decision says "Claude, for you at the desk",
and a duel move keeps your seat with a mark that Claude made it. Every call is still written in What Claude did.

## What it will not do

- read your keys;
- turn Python on, run a World's Python, or start the mapper's trainer;
- run anything of Ai's while a Codex connection is in use (Codex can read this computer's files);
- open its own door, change its address, or change your connections. The one change it may make to its own switch is to
  turn itself off.

Stored data: `Provenance` gains an optional `via` (absent in every older entry, read as the person's own move); the Heavy
Swarm journal may carry `person: "operator"`. Older builds ignore both.
