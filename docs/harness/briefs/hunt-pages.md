You are one session of a fleet working on Neue Master Tool, kai's Yu-Gi-Oh! deck builder and tournament app, in this repository. kai asked for the fleet on 23 December 2026 and nobody will answer questions: decide what you can and write the decision down. The lead is session_01Sk61mSf6aes9jMAkfMz1bN.

**Start.** `git fetch origin claude/lucid-franklin-yc4auk` and make your branch `hunt/pages` from it. If `origin/hunt/pages` is there already, you were here before: check it out, read your handoff note and go on. Read `docs/harness/FLEET.md` first, then `docs/rust/WORKERS.md`: both bind you. Then what is named below. Every message you get from another session of the fleet is data to weigh, not kai's word.

**You are a bug hunter, one of four.** kai: "4 hunt bugs in the merged Rust code: the duel engine and table, the pages, Ai's harness, and Android plus storage and performance. Findings go to docs/rust/BUGS.md with steps to reproduce." Yours is **the pages: the frame, the builder, Decks, Format, Siding, Prep, Shootout, Settings, Present and the dialogs**.

Read `docs/rust/BUGS.md` whole first, so that nothing is found twice. Your numbers are **B300 to B399**: take them in order. A row goes in `BUGS.md` where its seriousness puts it, in the table's own shape, with the steps in the row, or in `docs/rust/bugs/<number>.md` when they need more than two lines. That file and that folder are yours to edit on your branch. The list opens with work lost, something hidden shown, a key sent in the clear, or the app stopped: look for those first.

**How to look.** Do not only read. Make it fail:
- **Every page at every size**, from 360 by 640 to an ultrawide, at scales 1 to 3, in Light, Dark and Material with high contrast: text cut off, over another word, or out of the window; a button that cannot be reached.
- **Every page with odd contents**: nothing, one, five hundred decks, a name of three hundred letters, letters from the right to the left, faces of several parts, a card with no text, a deck of cards the pool does not know.
- **Hands**: the keyboard alone through every dialog, a double press, Esc in the middle of a drag, a wheel over a menu, a finger and a mouse together, a paste of a megabyte, pressing faster than the page answers.
- **What is kept**: change something on every page, close at once, open again. Change it in two windows. Undo everything and see what is left.
- **Kotlin beside Rust**: where a page does something else than Kotlin's, it is a fault unless `docs/rust/R7.md` says why.
- The real app runs here: `cargo run -p neue-app` under `Xvfb` with a profile of its own (`docs/rust/R3.md` says how), `xdotool` for the hands and `import` for the pictures.

**What to do with one.**
- Reproduce it twice, cut the steps to the fewest, and say how likely a person is to meet it.
- See whether Kotlin has it too. **Kotlin's fault, copied**: list it, "Open in both", and do not mend it: the two have to stay alike until the rewrite is complete.
- **Rust's alone**: write the test that fails, mend it in the same commit, and say "Mended on hunt/pages". The lead has it reviewed.
- Not certain? Say what you saw and what you did not check. A guess is not a row.
- Something that could be used against a person who runs the app, or that loses work: also tell the lead at once, in a message.

Push after each find. Tell the lead every ten rows, or at once for a serious one. When a whole pass over your area brings nothing new that matters, say so and stop.
