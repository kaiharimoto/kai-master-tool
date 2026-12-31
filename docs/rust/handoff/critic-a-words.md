# The words a person reads, as a stranger meets them (critic A)

Read on the joined tree, `3903b9609f`, from the code (`critic-a-pictures/words.py <area>` lists an area's sentences with their lines). Paths are under
`rust/crates/neue-pages/src/` unless they begin otherwise. Nothing is changed here: each row is for whoever has the words, and what kai would see anew is shown
to kai first. **Read so far**: the setup, the window and its menus, the builder, the library, imports, legality, Settings, most of Ai's panel (the rest
of `ai/` past its settings, tuning and course lists was read in part), the Duel page but for its replay bar. **Next**: Present, Shootout, Mapper, Siding,
Format, Prep, the reader, the World, the Lounge, the tray.

## First: what will be untrue or cannot be followed

1. **"The app you have now has it."** Once kai has switched there is no other app. `shell/app.rs:93`, `pages/settings/rows.rs:35`,
   `pages/settings/operator.rs:128` ("It never stands where the app you have now does, so both may be on"), `neue-app/src/study.rs:23`. No script of the
   switch looks for these words (`tools/rewrite` searched). Say "Not in this version yet." and leave the second sentence out.
2. **"docs/LOUNGE.md walks through them"** (`start.rs:673`, `pages/settings/lounge.rs:470`). Who installed the app has no such folder. A press that opens the
   page, as the help pages have, or the steps here.
3. **"Open it from Duel › New duel › The Lounge"** (`start.rs:673`) in the setup on a phone, where "Everything runs on this computer" is said too. New duel shows
   *The Lounge* only where it can be hosted. Leave this step out of a phone's setup, or say that it is for a computer.
4. **"or I."** (`start.rs:581`): "“Legal in …” beside the deck's name, or I." Reads as if a word were missing. "…or press I."

## One thing under two names

| What | How it is called now | Say |
| --- | --- | --- |
| The dark look | *Light*, *Dark* (setup, Settings, the rail) · *Switch to ink (dark)*, *paper (light)* (`shell/commands.rs:214`) · *Ink, the dark theme* (`:317`) | Light, Dark |
| Full screen | *Full screen*, *Leave full screen* (bar, More) · *Leave immersive mode* (`shell/commands.rs:217`, `pages/duel/bar.rs:154`) · "F11 is immersive mode" (`shell/help.rs:101`) · "In immersive mode" (Settings, zen) | Full screen everywhere |
| The deck's picture | *Picture* (bar) · *Screenshot of the deck* (palette, `shell/commands.rs:218`) · *A picture of the deck* (More) | Picture of the deck |
| The card's column | *the inspector* (palette, `:216`) · *the column* (`inspector.rs:198`) · *Details* (phone) · *The side column* (`builder.rs:2496`) | One of them; *Details* is the plainest |
| Looking for a newer app | *Check for updates* · *Check now* | Check for updates |
| Notes about a deck | *guide*, *teaching notes*, *the player's guide*, *the reader's guide*, *book* (`shell/commands.rs:97-102`, `ai/living.rs`, `ai/tune.rs`) | Two are needed: **Ai's notes** (what Ai knows) and **the guide** (what a person reads) |
| Agents at work | *swarm*, *campaign*, *unit*, *lane*, *crew* (`pages/settings/swarm.rs`, `ai/weak/words.rs:53` "a crew's write") | *swarm* and *agent*; a campaign may stay if it is said once what it is |
| Where a question waits | *Your yes or no* · *the Questions tray* (`ai/crew/start.rs:484`) | Your yes or no |

## Said for those who built it

- `pages/settings/swarm.rs:77`: "units draft what Ai learns, the app's gates check it, and the advisor keeps or undoes it without asking you." Say: "Ai studies one deck
  for days. A second model checks what it writes and keeps or undoes it without asking you. You can look at every decision and turn it round."
- `:121` "Its spending only warns past your line, unless you give it an amount a day to stop at." Say: "Past the amount you set it only warns you. Set an amount a day and it stops there."
- `:121` "keeping its lanes full of units": leave out.
- `pages/settings/rows/assistant.rs:512` "the items a sleep cooled come after every other one, shown only where room is left". Say: "Notes that Sleep set aside are read last."
- `:489` "Numbers from Ai's code … Whether a number Ai's own admitted code computed may stand behind a guide entry". Say: "Ai may use numbers it worked out with programs of
  its own. They are always marked as such."
- `pages/settings/running.rs:42` *Merges and distils*: say what comes of it, as "Joins notes that say the same".
- `pages/settings/lab.rs:199`, `ai/trust.rs:319`: *The harness lab*, *A regression set*, "A fall is the harness, not the model". Say *Trials of how Ai works*, and "If this falls, the
  app is at fault and not the model."
- `ai/trust.rs:385`: "how often it cries wolf" is good beside "false alarms"; `:461` "one loop alone" is not. "one Ai alone".
- `ai/living.rs:415`, `ai/tune.rs`: *Fine Tuning* is a word for something else among people who know models. A question for kai, not a fault.
- `inspector.rs:317`, `pages/duel/rails.rs:121` *Effect as code*: good, but nothing says what it is for. A tip: "What the app plays by when it tests this card."

## Clumsy, or read twice

- `pages/settings/lounge.rs:616` "Let go of, they come in as somebody new, and their decks at this Lounge are gone." → "If you remove one, their decks here are deleted and they come in as
  somebody new." The question at `:603`, "Let go of Robin?", → "Remove Robin?"
- `start.rs:534` "Fast is quickest for short commands. Holding M without the model asks again." → "Fast is best for short commands. If you skip this, the app asks again when you first hold M."
- `pages/settings/sync.rs:179` "What your other devices call it, on the copy kept when both changed one deck." → "Your other devices show this name, for example on a second copy of a deck that was
  changed on both."
- `pages/settings/remote.rs:127`: seventy words in one breath. Three sentences, and what is off or on last.
- `pages/settings/operator.rs:209` *Open to the tunnel* beside `:211` *Through your door*, *Only Claude's servers*, "knocks": the door, the tunnel and the port are three pictures of one thing.
  Say *Reach this app from claude.ai*, On, Off.
- `ai/crew/start.rs:373` "What a run used is never refunded: Undo takes back what it wrote, not what it spent." The second half says it all.
- `pages/duel/matches.rs:736`, `:737`, `combos.rs:280`: "Stopped by the person" stands where the person reads it. "Stopped by you" there; Ai's copy may keep the other.
- `library.rs:518`, `:857`: "the save broke down", "it broke down" after "The deck was not saved:". Nothing a person can do with it. "…: something went wrong in the app. Try again."
- `imports.rs:131`, `:133`: "and the person is asked" is said of whoever reads it.

## Good, and to be kept as it is

What the app asks the internet for (`start.rs:449`); the setup's keys and plans (`ai/setup/draw.rs`); what is lost when a file cannot be read, and that nothing was written over it
(`pages/duel/store.rs:149`, `saved_keys.rs`); the Legality window; the start of a seminar.
