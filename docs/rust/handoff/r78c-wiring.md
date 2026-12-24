# What R7.8c's screens need from R6.7d and R6.7e

Read off Kotlin's screens by the critic of pair A, 24 December. The screens are drawn over made-up data on `rust-work/r713`
until these exist. Names are Kotlin's; the port may shape them as it likes, if each row can still be answered.

**For all of them**
- **One value to draw from, and a wake.** A screen reads a copy that is whole (no half-updated state), and is woken when it is
  another (`ai/run.rs`'s `next` and `waker` do this for the panel). Nothing is asked for in a frame, and nothing polls. Only the
  recording seminar has a clock: it wakes four times a second while it runs and never while it is paused.
- **No file is read in a frame.** Kotlin's course strip, launcher and lab read files as they are drawn. Here the engine holds the list.
- **Every refusal is words from the engine.** The button shows them as its reason, and the engine refuses again when it is
  pressed: the state may have changed since it was drawn. The screen never decides alone.
- **Who pressed is the caller's.** Start, Keep, Undo, Begin, Allow and Good are functions the person's screens call. No tool,
  `DeskAction` or prompt reaches one. A law test names the callers, as `FeedbackLawTest` does in Kotlin.
- **After a restart** the first value drawn is folded from the files: a study is paused or waits for its login, a crew's tasks
  that were working are stopped, a campaign goes on or waits for Go on. A screen opened before that is read says so; it never
  shows an empty list as "none yet".

## R6.7d: crews and Heavy Swarm

**Start a swarm** (`CrewStart`)
- Reads: whether swarms run here; whether Ai answers now (Start waits for it); Ai's proposal (brief, preset, minutes or dollars,
  nothing else); each role's route as it resolves now, or why it does not; whether all are priced and whether one is a plan's app;
  what each route came to at the last start of this preset; what so many cards' effects would cost.
- Start: `CrewForm`'s profile with its budget and "nothing from outside". What the routes came to is kept only then.
- **In Kotlin a start that is refused as it is pressed says nothing**: the dialog has closed, `startCrew` gives null (Ai began to
  answer meanwhile) and the brief is lost. Here Start answers in words, and the dialog closes only when it began.
- Hold: a proposal never sets "nothing from outside", card effects or a route. Every preset's ceiling is Settings' own tiers.
  Until the routes are read the screen says so. Kotlin's Start is open meanwhile for a budget in minutes: the engine must
  resolve them again, and refuse.
- Choosing the orchestrator changes the panel's connection too, and the screen says so.

**Agents' models** (`RouteEditor`) and the campaign's orders need `liveModels(connection)`: a list that comes later, or none. A
model that is set and is not in the list stays in the menu.

**Start a campaign** (`SwarmStartDialog`)
- Reads: a unit's profile (its budget in words); the connections; `StartOrders`' two default orders; whether one maker decides alone.
- Start: the deck, its name, and both orders as they are shown. An empty order is refused.

**The advisor's journal** (`SwarmJournalDialog`)
- Reads: every campaign's standing entries, the newest first, with who decided, sure, same model, read from outside, reasons, the
  person's words and whether an undo is kept.
- Undo, Keep (`reverse`, which answers in words and runs the gates again), Agree, Good, Not good.
- **Kotlin shows the newest 200 and does not say that there are more.** An older one that is held cannot be reached at the
  desk. Give the count of all, and the held ones whatever their age; the screen should say how many are not shown.

**The crews' block and its reviews**: tasks with state, progress, report, why it ended; Stop for one and for all; each write
waiting for Keep with its words whole, whether it read outside, and Keep, Undo, Good, Not good.

**Your desk, on the phone** (`RemotePanel`, `SwarmPanel`)
- The feed with its questions, reviews, crews, profiles, schedules and `swarm`; whether it is live or the desk's last word by
  sync; `busy`; the replies to letters.
- The print that is signed is worked out on the phone from what it shows, for every item. One too long to show has no button.
- Cut without a word in Kotlin: decisions at 40, drafts at 30. "Keep these N" signs the first 20 held: say how many are left.

## R6.7e: courses, exams, seminars, the lab

**Fine Tuning's start** (`startTuning`, `startProfile`)
- Takes: the mode, the intensity, the deck to face, and the seminar (its id, day, length, lines said and things done).
- It **stops an answer under way** without asking, settles the last review, takes the "before" of every memory file, then begins.
  What was queued goes back to the box, as Stop does.
- The deck is fixed at the start, whatever the builder shows later. The intensity is kept as the next one's.
- A reader open on that deck's guide closes only once the session really starts.
- Learn from a seminar with none left (deleted meanwhile): Kotlin tells Ai to find the newest itself. Refuse, or say the same.

**Study a course** (`prepare`, `begin`, `resume`, `pause`, `tryNow`, `stop`, `dismiss`, `saveCopy`)
- `prepare(address)` gives a course, or the problem in words, which stands under the address and leaves what was typed.
- Reads for the strip: the course; its line; its problem, not said again when it is the same as the line; chapters and replays
  done and in all; pages, pictures and replays kept; videos waiting for the voice model; waiting for the login; when it tries
  again; whether there is more to study; whether an exam is being sat.
- Begin only after the person's own login, and never by itself at a launch. A study and an exam never run together.
- `orphaned(decks)` and `repoint(course, deck)`, which answers in words.

**The exam**: `refusal(course)`, start (and the control), stop, its line, the last sitting of each kind in words, and how many
held-out replays are read. Refused on Codex.

**Watch it study** (`StudyMonitor`)
- What it reads (a ref, a title, words, a picture and its caption), what it wrote in order (a kind, a ref, a title, words, when),
  and its thinking. Capped by the engine; the newest is told by its time and not by the count.
- Kotlin cuts an entry at 6,000 characters without a word. Say so on the screen.

**Replays** (`ReplayShelf`)
- The entries, and off the frame's thread a replay as it reads and its notes: "not read yet" and "cannot be read" are two
  answers. **In Kotlin a replay whose file does not read says "Reading it…" for good.**
- Add (refused while a course is studied), Remove (only one the person added), Play on the table.
- A held-out replay is refused by what plays it, not only by its button.

**Seminars**
- Recording: paused, time gone, whether the sound failed and why. Pause, Mark, Stop.
- The list: each with its sound's size, how far it is written out, whether its sound is being prepared; one written out at a time.
- Write out, stop writing out, delete the sound, delete it all: each refused while that seminar is recorded or written out.
- Its duels, opened as replays that are not kept until the person keeps them.

**The lab**
- What runs, today's spend and all of it, the trials, the pairs left. Allow and the budget are the person's alone.
- A pair is two run ids, left and right, **with nothing that says which way wrote which**: not in a title, a menu, a file's name
  or the window's tree that the operator reads.
- `pick`, `openPair`, `keepDraft`, `undoDraft`, each with its problem in words.

**Test scores and Shootout's ablation**: the sets with their last run, verdict and cost; how far a run is; what it will cost before
it starts; its problem; Run and Stop. A set is refused in words on a plan's command-line app.

## Decided by nobody yet
- **A start under an answer that is still coming**: Fine Tuning stops it, a swarm waits for it. The same rule for both would be
  simpler to learn: waiting loses nothing. Kept as Kotlin has it until the lead or kai says.
