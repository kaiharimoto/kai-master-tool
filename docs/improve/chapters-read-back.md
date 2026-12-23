# A crew reads back what it wrote before it may end (entries 14 and 8, the part code can hold)

**Now.** A crew ends when every part of its plan is marked done (`CrewCarryOn`). A root that writes a chapter and marks it
`[x]` in the same breath has finished. On 4 December each crew wrote its one chapter and ended 7 to 10 minutes into a budget
of two hours, and kai called the guide "not coherent". Nothing asks whether anyone read a chapter after it was written.

**What will happen.** Before it lets a run end as done, the supervisor asks one question of the run's own tool calls: which chapters did
this crew write and never read to the end afterwards?
- If there are any, it cues the root once more, naming them: "You wrote these chapters and have not read them back: “Openings”,
  “Siding”. Read each one to its end, and mend what does not hold together."
- A chapter counts as read back once the root or one of its agents has read it to its last page after the crew's last whole write of it
  (`write_chapter`, `revise_prose`). A small edit (`replace_block`, `add_section`) does not ask for another reading, so
  mending never starts a circle.
- The present limits stand: the budget, kai's Stop, 40 cues, and an end after three cues that changed nothing. Being read
  back counts as a change here, or a crew that only reads would be stopped as idle.
- It holds for a crew that has a profile, as the cues do now. A run that wrote no chapter ends as today.

**What it does not do.** Judge the chapters. No model's opinion of a chapter decides anything (AUTONOMY A1): code sees only that
the reading happened. The rest of entry 8, a list of repeated passages and of chapters on minor cards, is a piece of its own.

**Touches.** `ai/crew/read_back.rs`, new and pure: tool calls and their answers in, chapters out. `CrewCarryOn.next` takes the list.
The desk's side, which hands it the calls, comes with R6.7d.

**Proof.** A chapter written, then read in three pages, two of them, or out of order; read before it was written; written twice;
mended after its reading; a refused write; a chapter removed; an agent's reading; and the run that ended after 7 minutes, made up again.

**Lanes that move.** None while the list is empty. `crew-words` keeps every case; a case with a list would be Rust's own.

**Open, for the critic.** Is a reading by an agent enough, when the root is the one who can mend?
