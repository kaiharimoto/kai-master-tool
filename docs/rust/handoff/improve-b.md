# improve/b: the builder of improvement pair B

**Branches.** This one has the notes and the designs (`docs/improve/`). Each redesign is built on `improve/<name>`, cut from
the lead's newest commit, and is never merged before the rewrite is complete.

**Ranking**, by what each would save kai and Claude over years against its size, 23 December 2026:
1. **Your decks from the builder's bar**, and a title that says it opens. S. Every change of deck, every day; three strangers'
   first stop. Everything it needs is in Rust.
2. **The event's field written where the event is**: forty presses to eleven, no decklist needed. M if a deck known by name is an
   ordinary deck with no cards yet in the event's web, which stores no new shape. Prep and Format are in Rust.
3. **The filters' first page**: Type, Level and Attribute before anything else. M. Every search. Waits for R7.13's panel.
4. **The phone's split view**, half a row of cards under six rows of words. M. Every deck built on a phone. Waits for R7.11.
5. **An opponent on Siding belongs to one deck** and vanishes with another open. M. Goes with 2.
6. **What the app can play of a deck**, counted before a game against it. S for the count; the seat is R7.8's, and whether it is
   offered at all is kai's.
7. **"Ex" and "Si"** over the deck. S. Seen only where the row is narrow.
8. **57, a tablet held upright takes the phone's dock.** M. After R7.11.
9. **Ai for someone with no key; a guide begun without Ai.** M. Designed and tried already; their pages are not in Rust.
10. **42 and 43, Settings and the inspector built twice over.** Kotlin's own costs. To be measured in Rust before anything is said.

**Left out.** 16 and 89 to 102, which both apps keep alike until the rewrite is complete. 56, which is kai's. The menus of
choices as wide as the window: in Rust every menu stops at 320 already (`MENU_MOST`, `shell/menu.rs`).

**Done, waiting to be read and tried.** 1, [your decks](../../improve/your-decks.md), on `improve/your-decks` (`d143f89f`).
Asked of `usability/first-deck`: its word on the design, and a stranger told "open your other deck".

**In hand.** 2, the event's field. Asked of `usability/practice` whether it has any of it in hand. The idea, not yet checked
through: a deck known by its name is an ordinary deck with no cards yet, in a web made for the event as the first name is typed
(`Webs::create`, `Webs::add`). To check: how Siding, coverage, the odds and a `.ydkw` read a deck with no cards.

**Checks**, for 1. `neue-pages` whole, every test binary: 712 passed and 10 failed, the 10 being those that hold pictures and
words to Kotlin's; each reading that differs is the title, `Decks`, or what stands after them in the bar
(`docs/improve/your-decks.md`). After the last change its own tests, Decks, webs, Siding, events, keeping and the window's ways
were run again, and `neue-store`. Clippy clean for both crates. Not run: Android, the phone's shots by eye, the other crates.

**Found.** With Auto save on, a change made within 1.5 s of opening another deck is lost, in both apps. The lead has listed it.

**How long things take here.** `shootout` and `webs_shots` run a quarter of an hour each in a debug build; run them beside
the rest, not after.
