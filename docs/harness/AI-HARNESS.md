# Ai's harness, against the leading agent harnesses

kai, 2026-12-08: "start autonomous improvement on the harness side of things. i want it to really be like claude code and
other harnesses and really make our output and process efficient and accurate". This is the map for that work on **Ai's own
harness inside the app** (`app/core/.../core/ai`, run by `neue/ai`), measured by the lab (`docs/harness/LAB.md`). The work on
the harness Claude itself works in is `docs/harness/PLAN.md`, a separate thing.

It runs under `docs/AUTONOMY.md`. Every gap below names the problem it would fix and where it was seen (A8); none counts as
fixed until a trial the loop did not grade says so, paired with kai's own pick (A1, A2). The first task measured is writing
the reader's guide (`MODE_WRITE`, the `write-guide` skill, `reader_guide`) for kai's deck on kai's DeepSeek connection.

**Evidence marks.** *(code)*: read in the source at `main` 28651ae. *(CI)*: computed by a test in CI, run id given.
*(trace)*: kai's own `ai/traces/*.jsonl`, read through the operator (rounds and tokens, never words). *(to measure)*: a
hypothesis the lab tests; until then, my word only. No vendor's prompt text is copied here or anywhere in the lab.

## 1. The harness as it is, on the guide task

A write run is started from Fine Tuning's launcher or the reader's empty page (`AiState.startTuning(MODE_WRITE)`):

| Part | What it does today | Where |
|---|---|---|
| System prompt | The full chat prompt: soul, the app's ten pages, how to work in the side panel ("about 360 points wide: short paragraphs and lists"), the chart and card blocks, the face and `express`, the rules primer, the person's profile, Ai's notes, the index of every skill, then one paragraph: read the `write-guide` skill with `skill_view` first. Frozen for the conversation, so a provider's prefix cache holds it. | `PromptBuilder.full` *(code)* |
| First message | An `<app_context>` block (date, device, page, the open deck, the guide's notes within their room) and the brief: "Write the reader's guide for … Intensity: … chapters …". | `AiState.send`, `writeBrief` *(code)* |
| Tools | Every tool of the build but the ones that change decks (`AiTools.barredIn(MODE_WRITE)`), as the person's tiers leave them: duel, World, Present, Shootout, Mapper, crews and the rest, each spec re-sent every round. | `AiRun.respond` *(code)*; size *(CI, §5)* |
| The skill | Fetched by a `skill_view` round; its 6,000-odd characters then sit in the history as an ordinary tool result. | `AiMemoryTools.skillView` *(code)* |
| Loop | `AgentLoop`: rounds up to the intensity's steps × 2 (Quick 40, Standard 120, Deep 240); tools one after another; two retries on a stumble; a result held to 16,000 characters head and tail; past 80 % of the window, tool results older than the last six turns cut to 600 characters; one hard prune on overflow; a summary only when a *run starts* past 60 %, never inside one. | `AgentLoop`, `Compaction`, `AiContext.summarizedIfLong` *(code)* |
| Window | DeepSeek models are read as 128,000 tokens unless the connection says otherwise. | `ContextWindows.of` *(code)* |
| The book tool | `reader_guide`: outline, set_outline, set_front, facts, write_chapter (one whole chapter as one JSON object), read_chapter, remove_chapter. A chapter with one name that is not a card, or one percentage no tool computed, is refused whole. `claude/operator-loop` adds paged read_chapter, `replace_block` and a `base` for rewriting a written chapter (lands at checkpoint 2). | `AiMemoryTools.readerGuide`, `BookWriter` *(code)* |
| Numbers | Every number in a chapter must be in `reader_guide facts`, a `hand_odds`/`calculate` result in this conversation, the guide's notes, or marked "(estimate)". | `Evidence`, `Numbers` *(code)* |
| Checking | The fact-check reads Ai's *reply* after the run, not the book. Nothing checks the book as a whole before the run ends. | `AiHelpers` *(code)* |
| Effort | The intensity's effort (medium / high / xhigh). The OpenAI-compatible wire sends `reasoning_effort` only for providers that take it (OpenAI); a DeepSeek connection sends none. | `Providers`, `OpenAiChat` *(code)* |
| Caching | Anthropic: cache marks on the system prompt and the newest turn. DeepSeek: the provider's own automatic prefix cache — kai's agent runs read 90 %+ of their prompt from it. | `AnthropicBackend` *(code)*; `2026-12-04.jsonl` *(trace)* |
| Tracing | Every run: rounds, tokens, tools, time, cost, never words. | `RunTrace`, `tracedFor` *(code)* |

## 2. What the leading harnesses do (as publicly documented)

Read from their public documentation and engineering write-ups; summarised in my words.

- **Planning and todos.** Claude Code keeps a visible todo list the model updates as it works; Codex CLI has a plan tool.
  Manus wrote that rewriting the plan near the end of the context keeps the goal in the model's recent attention.
- **Subagents with scoped tools.** Claude Code's subagents each get their own context window, instructions and a tool
  allowlist, and hand back only a summary, so the main context stays small.
- **Compaction and context editing.** Claude Code compacts a conversation into a summary near the window's end; Anthropic's
  API offers context editing that clears old tool results (and optionally the calls' inputs) server side, keeping a stub.
  Anthropic's "Effective context engineering for AI agents" frames the whole job as keeping the smallest set of high-signal
  tokens in the window.
- **Tool-result caps and compact tool outputs.** SWE-agent's agent-computer interface paper found that concise,
  windowed tool outputs and informative errors raised task success; Claude Code caps a tool's output.
- **Edit-in-place instead of whole rewrites.** Claude Code's Edit takes an exact old string and its replacement; Codex uses a
  patch format; Aider publishes benchmarks showing search/replace and diff edit formats beat whole-file rewrites for capable
  models, at a fraction of the output.
- **Verification passes.** Anthropic's "Building effective agents" describes the evaluator–optimizer loop; SWE-agent runs a
  linter on every edit and refuses an edit that breaks syntax; Claude Code is encouraged to run tests before saying done.
- **Prompt caching and stable prefixes.** Anthropic's prompt caching rewards an unchanging prefix; Manus called the cache hit
  rate the single most important number for an agent in production, and advised append-only context, deterministic
  serialisation, and masking tools rather than removing them mid-run (removing breaks the cache).
- **Parallel tool calls.** Current models and harnesses issue independent reads in one turn; Claude Code runs read-only
  tools at once.
- **Skills loaded on demand.** Claude Code's skills show only a name and description until used, then load their body.
- **Hooks.** Claude Code runs the person's commands before and after a tool, deterministically, outside the model.
- **Memory files.** CLAUDE.md and AGENTS.md: instructions read at the start of every session, kept by people and by the agent.

Sources: Anthropic, *Building effective agents* (2024) and *Effective context engineering for AI agents* (2025),
anthropic.com/engineering; Anthropic API docs on prompt caching and context editing; Claude Code docs (memory, subagents,
hooks, skills), code.claude.com/docs; Yang et al., *SWE-agent: Agent-Computer Interfaces Enable Automated Software
Engineering* (2024); Aider's edit-format docs and leaderboards, aider.chat; Manus, *Context Engineering for AI Agents:
Lessons from Building Manus* (2025); DeepSeek API docs, *Context Caching*.

## 3. Gaps, ranked

Ranked by expected effect on the guide task × how sure the evidence is × how cheaply a variant isolates it. "Knob" is the
`HarnessVariant` field that tests it; a named lab behaviour is code in the lab, off by default, never the shipped path's.

| # | Gap | The problem it would fix, and where it was seen | Expected effect on the guide | The variant that isolates it |
|---|---|---|---|---|
| **H1** | **The tool list is the whole app's.** | A write run is offered every tool that does not change a deck — duel, World, Present, Shootout, Mapper, crews — re-sent every round *(code)*: 155 tools, about 35,000 tokens a round, of which about 31,000 are tools a book never uses (§5, *CI*). Duel mode already cut its list for the same reason in 1.0.85 ("about twelve thousand tokens the table never used", `AiTools.DUEL`). On a 128k window it also brings pruning closer (H3). | Fewer tokens a round and a later prune; fewer stray calls (each answered "not in this run" in the lab and counted). Quality: none expected, or a little from less distraction *(to measure)*. | `tools.only` = the book's tools. |
| **H2** | **The skill is fetched, then cut.** | The mode's whole job is one skill, read by a `skill_view` round into an ordinary tool result. Once the run passes 80 % of the window, tool results older than six turns are cut to 600 characters — the skill included — so late chapters are written without the block schema and the chapter plan *(code: `AgentLoop`, `Compaction.prune`)*. | Fewer refused chapters late in a run; late chapters closer to the skill's shapes; one round fewer *(to measure)*. | `skillsInPrompt: ["write-guide"]`, `tools.remove: ["skill_view"]`. |
| **H3** | **What the run wrote is never shortened.** | Each written chapter stays whole in the history as the call's input (only tool *results* are pruned), and no summary is made inside a run *(code)*. A Standard book on a 128k window should outgrow it: the overflow prune once, then failure *(to measure; no write run on DeepSeek is traced yet)*. | Standard and Deep runs that finish; cost per chapter flat rather than rising *(to measure)*. | Behaviour `clear_written`: a chapter's call input older than 4 turns becomes a line naming it; its words are on disk (`read_chapter`). |
| **H4** | **A chat panel's prompt for a book.** | "Short paragraphs and lists", "about 360 points wide", charts, card blocks, the face and `express`, a page map — in a run whose output is a long book in tool calls *(code)*. | Longer, fuller sections; fewer tokens *(to measure)*. | `prompt` edits: replace "The app" and the panel lines with a writer's brief; remove what a book never uses. |
| **H5** | **A chapter is accepted whole or not at all.** | One unknown name or one unsourced number refuses the whole chapter, which is then sent again in full: the output tokens twice, and sometimes a shorter chapter the second time *(code: `BookWriter.writeChapter`, the number check)*. Checkpoint 2's `replace_block` fixes a block of a chapter *already kept*, not a refused one. | Fewer output tokens; fewer chapters lost to repeated refusals *(to measure)*. | Behaviour `partial_chapters`: keep the sections that pass, name what to fix in the rest. |
| **H6** | **No check of the book before the run ends.** | Nothing compares the book with the deck before Ai stops: cards in no role, planned chapters unwritten, lines with no "stopped by", matchups of the web with no ledger *(code)*. The leading harnesses run their tests or linters before "done". | Coverage up (measure d), at a few rounds' cost *(to measure)*. | Behaviour `verify`: once, when the run would end, the app's checklist is handed back as the next message. |
| **H7** | **Numbers are learned by refusal.** | A chapter's number is refused unless a tool computed it; the facts are one call away but the model meets the rule when a write fails *(code)*. | Fewer refused writes; more numbers with proof (measure c) *(to measure)*. | Behaviour `facts_up_front`: the deck's facts in the first message. |
| **H8** | **Look-ups one a round.** | Reading cards and the deck is many rounds, each re-reading the whole prompt *(code: sequential tools; `card_info` takes 12 names)*. | Fewer rounds and tokens; no quality change expected *(to measure)*. | `prompt` edit: "call independent look-ups together; card_info takes up to twelve". |
| **H9** | **Pruning breaks the cached prefix.** | Pruning rewrites old results in place each round once past 80 %, so the provider's prefix cache misses from the first cut turn on *(code)*; kai's runs depend on the cache for cost *(trace)*. | Cache hit share up past the prune point; cost down *(to measure)*. | `loop.pruneAt`, `pruneKeep`, `pruneTo` (rarer, larger cuts). |
| **H10** | **Every DeepSeek run thinks at "high".** | The compatible wire sends `reasoning_effort` only for a provider marked `sendsEffort` (OpenAI alone) *(code: `Providers`, `OpenAiChat`)*. DeepSeek's own documentation says thinking is on by default at effort `high`, and that `reasoning_effort` takes `none` (thinking off), `low`, `high` or `max` (`minimal` read as `low`, `medium` and `xhigh` as `high`); `thinking: {"type": "enabled"|"disabled"}` overrides it, and with tools the `reasoning_content` must go back on every later request or the API answers 400 ([Thinking Mode](https://api-docs.deepseek.com/guides/thinking_mode), [Chat Completions](https://api-docs.deepseek.com/api/create-chat-completion), read 2026-12-08). So on kai's connection Quick, Standard and Deep differ only in rounds, and every round pays for high-effort reasoning in output tokens. | `low` or `none` could cut output tokens a good deal; `max` might lift the book *(to measure)*. | `loop.effort`, once the lab's wire may send it on a DeepSeek connection (a one-line preset change; the shipped default stays as it is until a trial says otherwise). |
| H11 | No plan kept in view. | The outline is the plan and `reader_guide outline` reads it back; nothing re-states it near the end *(code)*. Low: each write's answer already says what is left. | Small *(to measure)*. | `prompt` edit asking for the outline before each chapter. |
| H12 | Reading inside the main context. | Card texts and siding are read into the writer's own history; `delegate` exists but is not suggested in this mode *(code)*. A helper's summary would be smaller, at a helper's cost. | Unclear; lowest priority. | `prompt` edit suggesting `delegate` (not answered in the lab yet). |
| **H13** | **The last round still offers tools.** | A run that reads to its step limit ends on a tool call and hands back nothing: the helper's report is then "(The helper ran out of steps; this is what it had.)" over one opening sentence *(code: `AgentLoop`, `PromptBuilder.HELPER_CUT_SHORT`; trace, §6)*. Public practice is to spend the last step on an answer without tools (smolagents' `provide_final_answer` when `max_steps` is reached) or to tell the model the steps it has left (LangGraph's `RemainingSteps`). | For helpers and crews, a report every time; for the guide, chapters written before the limit rather than reading to it *(to measure)*. | Behaviour `steps_left` (a line in the last tool result of the last few rounds); the final round without tools is a loop change for helpers, outside the guide lab. |
| **H14** | **The fact-check runs out of steps on a chapter.** | The pass after a long answer is a look-only helper with a small step limit; on chapter-length answers every traced pass ended "out of steps", each after about 30–50 `hand_odds` calls, its first ones failing *(trace, §6)*. Its verdict is then partial, and the claims left unchecked are not said. | A complete check, or an honest "checked N of M" *(to measure)*. | **Fixed as a bug** (the orchestrator, 2026-12-08): a pass that runs out says so on its line and in `AiSession.checks` (`Check.complete`), and lists what it never reached as unchecked (`Claim.checked`), never ok; its cap is unchanged. A larger cap is a lab variant. |

**Not gaps for this task.** Memory files (SOUL/USER/MEMORY and the guide's notes) exist and are scoped. A todo tool exists.
Results are capped (16,000 characters). Outside text is enveloped (`Untrusted.wrap`). Numbers carry proof. Every run is
traced. Hooks would serve the person's own automation; the guide task needs none.

## 4. Order of trials

1. **A/A first**: baseline against a copy of itself under another id, five pairs. It measures the noise every later reading
   is read against, and proves the lab finds "no difference" when there is none.
2. **H1** (tools) and **H2** (the skill): cheap, data only, the largest expected token effect.
3. **H3** (`clear_written`) on a **Standard** trial: the one most likely to change whether a run finishes at all.
4. **H5**, **H6**, **H7**: the book's quality, read mostly by kai's pick and the blind judge.
5. **H4**, **H8**, **H9**: wording and cache.

A variant becomes the shipped default only on a named trial's numbers and kai's own pick between two unlabelled books
(`docs/harness/LAB.md` §6), and then as a change to the shipped code with its own tests — never by loading a variant file.

## 5. Sizes (CI)

Printed by a one-off test (`ScratchSizeTest`, removed after) in CI run 47970788984 on `claude/ai-lab` (3cd98e3, job "Core
tests"), with the default soul, the built-in skills and every tier on; characters, and about four characters a token
(`Compaction.CHARS_PER_TOKEN`):

| What | Count | Characters | About tokens |
|---|---|---|---|
| The write mode's system prompt | 7 sections (the soul's Voice and Craft, The app, the rules, Memory, Skills, the write paragraph) | 19,935 | 5,000 |
| Tools offered to a write run | 155 | 141,252 | 35,300 |
| Every tool of the build | 183 | 158,586 | 39,600 |
| The tools a book is written with (reader_guide, memory_read, memory, get_deck, get_siding, get_web, card_info, rulings, resolve_cards, hand_odds, calculate, skill_view, search_cards, todo_write, playbook_search, playbook_read) | 16 | 16,399 | 4,100 |
| The `write-guide` skill | 1 | 6,017 | 1,500 |
| The largest specs | present_edit 5,015; world_app 3,016; search_cards 2,866; deck_propose 2,810; deck_compare 2,416; hand_odds 2,324 | | |

So a write run's every round re-reads about 40,000 tokens before the first word of history, of which about 31,000 are the
specs of tools a book never uses; on a window read as 128,000 tokens, pruning (at 80 %, about 102,000) starts once the
history passes roughly 62,000 tokens.

## 6. What kai's runs show (traces, 2026-12-07)

Read through the operator, read-only, from `ai/traces/2026-12-07.jsonl` and one crew's log on kai's desk: the shipped
harness on kai's DeepSeek connection, writing new chapters of the reader's guide. Traces hold rounds, tools, sizes and ends,
never words; only shapes are copied here, never the deck, the field or the book.

| What | Seen |
|---|---|
| Two long runs (chat mode; one of them a crew's root) | 24 rounds each, both ended **out of steps**. Each read the existing book a chapter at a time: 12 `reader_guide` reads, about 104,000 and 115,000 characters. One wrote nothing; the other wrote at its last rounds, the first write refused. |
| Four narrower runs (one chapter each, read at most 8 rounds) | 8–13 rounds, all **done**, each kept its chapter. Two of the four had the first write refused (one twice) before one was kept: H5 and H7 in the wild. |
| Numbers | 5–35 `hand_odds` and up to about 40 `calculate` calls in a single chapter's run, many in one round: the model computes each number so the chapter passes the number check (H7; `facts_up_front` hands them over at the start). |
| The fact-check after each chapter | Three traced, 8 rounds each, all **out of steps**, about 30–50 `hand_odds` each, the first ones failing (the trace keeps no reason) (H14). |
| A crew's helpers | Six scouts; one read seven decklists and card texts for all twelve of its steps (about 38,000 tokens, 42 seconds) and handed back one sentence (H13). The root then re-asked with "read at most …" and two smaller scouts finished in 9 steps each. |
| Cache | 96–99 % of input tokens were read from the provider's cache in every run. After the `compact` tool ran, one round sent about 33,000–35,000 tokens uncached and the cached prefix fell from about 114,000 tokens to 52,000: compaction resets the prefix once (H9's cousin; cheap at this provider's cached price, not free). |
| Cost | The crew's helpers together: about 222,000 tokens, $0.15. A long root run read about 2.1 million cached tokens and wrote about 31,000. |

What this changes in the order of trials: **reading the whole book before writing** is the largest waste in kai's own runs,
and it is not on the gap list above as a harness fault — it is what the shipped brief and skill invite when a book already
exists. The textbook brief (`LabBriefs.TEXTBOOK`) and `RunRecord.firstChapterRound` measure it; a variant that offers the
book's outline instead of its chapters (`reader_guide outline`) is the cheap test, after H1 and H2.
