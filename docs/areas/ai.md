# Ai, its tools and what it knows

Paths are under `rust/crates/`.

**What it does.** Ai answers beside every page and works the app through tools, on the same state the person's clicks change. The person
brings the connection: a provider's key, a plan's own command-line app, or a model on their network. With Ai switched off nothing of it is
left on screen.

## The files that matter

| File | What |
| --- | --- |
| `neue-core/src/ai/ai_tools.rs` and the `*_tools.rs` beside it | The catalogue: every tool's name, words and input |
| `neue-core/src/ai/tool_tiers.rs` | What a tool does: read, change, delete, reach outside. The person allows by these |
| `neue-core/src/ai/ai_modes.rs` | What a conversation of each kind may do |
| `neue-core/src/ai/prompt/`, `skills/` | What Ai is told |
| `neue-core/src/ai/memory/`, `playbook/`, `evidence/`, `brain/` | What it remembers, how a deck plays, the proof behind each number |
| `neue-core/src/ai/goal/`, `questions/`, `lint/`, `report/night/`, `better/` | What a night works towards, asks, is refused and tells: [a page of its own](nights.md) |
| `neue-pages/src/tools/` | What each tool does. `mod.rs` lists the groups, `policy.rs` decides whether a call may be made |
| `neue-pages/src/ai/` | The panel: the conversation, its box, setup, memory, test scores |
| `neue-ai/src/` | The wire of each provider (`anthropic.rs`, `open_ai.rs`, `gemini.rs`, `cli_backend.rs`), a conversation that runs (`talk.rs`) |
| `neue-runs/src/` | The panel's runs joined to the window |

## Add a tool

1. **Its words**: a function in `neue-core/src/ai/ai_tools.rs` (or the `*_tools.rs` of its subject) that returns a `ToolSpec`: name, what it
   is for, the input's schema, its `ToolGroup`. Set `spec.phase = 2` unless it is part of the first release's harness; a build offers up
   to 3. A subject's file adds it at the end of its own `all()`; one of no subject goes at the very end of `ALL`, after the `extend`s.
2. **What it is allowed as**:
   - it only looks: at the end of `READ_ONLY_LISTED` in the same file. Helpers and look-only agents then have it;
   - it reaches outside the app: `OUTWARD` in `tool_tiers.rs`, and `reads_outside` in `crew/taint.rs` when it brings words in;
   - it deletes: `spec.destructive = true`;
   - it changes a deck: `DECK_CHANGING`;
   - none of these: it changes something, and is asked about as a change.

   **Every tool that changes anything, a deck or not, joins two lists more, and some a third.** A test fails without each:
   - what it touches, for a crew's scope: `crew/scope_targets.rs`;
   - whether the person reviews what a crew wrote with it: `REVIEWED` in `crew/review_targets.rs`, with its file in `target`, or `UNREVIEWED`
     under the reason that is true of it. The lane `crew-review` moves. `neue-core --test crew` asks both of every such tool;
   - if that reason is `NONE_YET`, what the morning report calls the change: `changes` in `report/night/telling.rs`. `neue-core --test nights` asks it.

   And one question no test asks: may a crew do it with nobody there? If it is the person's alone under a crew, it joins `PERSONS_UNDER_A_CREW` in
   `crew/claim_scope.rs`, and the refusal says so.
3. **What it does**: a line in the `answer` of its group in `neue-pages/src/tools/`, returning `Answer::ok(what the model reads, one line for
   the chat)` or `Err(words that teach)`: which field is wrong, and what to send instead. **Do not ask a field by `must`** as the older tools do: it
   answers with Kotlin's own `NullPointerException`, which teaches nobody; a new tool says its own words. Long work is done off the window's thread and answered as `Reply::Waits`. A new group is one line in
   `Host::new`.
4. A tool that writes about a deck asks [the deck's rules](nights.md#hold-one-more-of-ais-doors-to-the-rules) last. One that changes what the person
   made by hand is a question to them first: [the tray](nights.md#have-ai-ask-before-something-of-yours-is-changed).
5. `cargo test -p neue-core --test ai_tools && cargo test -p neue-pages --test tools_law`, then the
   [kept answers](../../CLAUDE.md#the-kept-answers): `ai-catalogue` moves, and for a tool that changes something `crew-claims` and
   `crew-review`. Add a case of your tool's own to `ai-tiers`: it says what it is allowed as, and that lane moves by nothing else. A tool that a crew is offered is a
   line in `only_here.rs` as well ([whole crews](../../CLAUDE.md#the-kept-answers)).
   `cargo test -p neue-pages --test tools` moves too, by words that count or list the tools: `agent_roles` names each one a look-only agent
   has, and `context_status` says how much of the conversation the tools take. `NEUE_ANSWERS_WRITE=1` writes them.
6. **Its test**: in `neue-pages/tests/tools_learn.rs` and its neighbours a tool is called as the panel calls it, on made-up decks, with no model:
   that is enough for what it answers and what it changes. To see it at work in a real run, a made-up model calls it: `neue-runs/src/tools_tests.rs`, whose `Room` is the
   window with the panel and whose `Says` is what the model says to each request. `neue-ai/tests/scripted/` is the same for a run without a window.
   No test asks a real provider.
7. **Who is told of it**: a tool's own words reach every model that is offered it. If it is a step of work that a skill teaches
   (`neue-core/src/ai/skills/`), that skill has to name it, or Ai goes the old way. The lane `ai-skills` moves with its words.

## Add a kind of conversation

A `MODE_…` constant in `neue-core/src/ai/chat.rs` and its row in `ai_modes.rs`, which says what it may not touch.
`every_mode_of_a_conversation_has_its_row` in `neue-core --test ai_tools` fails without one. An older build reads an unknown mode as a chat.

## Add a provider

Its row in `neue-core/src/ai/providers/providers.rs`. If it speaks the OpenAI-compatible wire that is all, apart from fields of its own that
must go back to it (`wire/`). Its host goes on the list of `neue-net`.

## What breaks when done wrong

- **A tool nobody may refuse**: one that acts for the person and is listed as reading. Tiers are the person's only brake.
- **Words from outside handed over bare.** They go through `web::untrusted::wrap`, or a web page can give orders.
- **What a past conversation says told without where it was read.** `recall` and `session_search` hand what they find to the policy (`Found`), which gives what is
  not from outside the app, and the rest only where it is asked for (`memory/quoted.rs` in `neue-core`). So does any new tool that gives words of other conversations.
- **A number without its proof.** A percentage in a guide is refused unless a tool of the same conversation computed it. A new tool that
  computes joins the lists in `evidence/`.
- **A stored conversation's shape.** A new `Part` makes an older build drop the turn: add a field with a default instead.
- **A memory file put whole into a prompt.** What is known has no cap, so a file may be a megabyte. `memory_budget.rs` (`pick`) takes the entries
  that matter to this question and says how many more there are; `tagged` marks them, or the panel counts them as the page's.
- **A picture's bytes in a conversation.** The file is kept beside it and its bytes are put in as it is sent.
- **What an agent, a schedule or Claude wrote read as the person's.** Such a turn says who wrote it (`ChatTurn`'s `by`). What the person said is
  asked of `person_words`, and it alone can prove a number or be remembered of them.
- **Work kept back from Ai sent to an app that reads the disk**: an exam, a blind judging. Ask `blind_work` first.
- **A name put into Ai's words as it is stored.** A deck's, a web's and a group's go in by `named()`, on one line, or a name can begin a line that
  reads as the app's (`neue-lanes --test names_law`).
- **A skill's file written past `skill_files.rs`**: what it said before is lost, and nobody can go back.
- **What an advisor disputed written before a tool was run on it** (`check/disputed.rs`), however sure the model is.
- **What Ai wrote into memory by itself after a chat left unmarked.** `memory/remembered.rs` knows each such entry by its print, and the person has
  Undo beside it.
- **An entry that Ai wrote after reading outside the app given as if it had not.** `memory/read_from.rs` keeps which, beside the file, and
  `tools/read_from.rs` sets it round every write and says it before whatever gives the entry. A new place that Ai writes joins its `TOOLS`.
- **A person's name in what the app says of whoever owns it.** It is *the owner*, and the host of a Lounge *the host*, unless they said a name
  (`neue-lanes --test owner_words`).
- **A changed prompt in a running conversation.** Its first instructions are written once; a change is told in the next message.
- **A model's name written from memory.** They come from `providers/model_names.rs`, and stand in no commit's own words.

Its tests: the `ai_*` and `tools_*` files in `neue-pages/tests/`, `neue-ai/tests/`, `neue-runs`' own.
