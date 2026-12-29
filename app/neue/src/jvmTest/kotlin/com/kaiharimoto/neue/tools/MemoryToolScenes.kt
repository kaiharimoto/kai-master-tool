package com.kaiharimoto.neue.tools

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.brain.BrainCheck
import com.kaiharimoto.mastertool.core.ai.brain.BrainChecks
import com.kaiharimoto.mastertool.core.ai.code.Admission
import com.kaiharimoto.mastertool.core.ai.code.CodePaths
import com.kaiharimoto.mastertool.core.ai.code.CodeTools
import com.kaiharimoto.mastertool.core.ai.evidence.Evidence
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.evidence.Proof
import com.kaiharimoto.mastertool.core.ai.evidence.Proven
import com.kaiharimoto.mastertool.core.ai.exam.ExamAnswer
import com.kaiharimoto.mastertool.core.ai.exam.ExamLog
import com.kaiharimoto.mastertool.core.ai.exam.ExamRun
import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.tools.DeckToolScenes.BEGAN
import com.kaiharimoto.neue.tools.DeckToolScenes.DAY
import com.kaiharimoto.neue.tools.DeckToolScenes.ai
import com.kaiharimoto.neue.tools.DeckToolScenes.badly
import com.kaiharimoto.neue.tools.DeckToolScenes.call
import com.kaiharimoto.neue.tools.DeckToolScenes.chat
import com.kaiharimoto.neue.tools.DeckToolScenes.codes
import com.kaiharimoto.neue.tools.DeckToolScenes.decks
import com.kaiharimoto.neue.tools.DeckToolScenes.webs
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject

/** What the tools of Ai's memory, its skills, its past conversations and the reader's guide are asked. */
object MemoryToolScenes {
    private val json = Json { encodeDefaults = true }

    private fun ran(tool: String, input: JsonObject, said: String) = listOf(
        ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse("$tool-1", tool, input)), BEGAN),
        ChatTurn(Role.USER, listOf(Part.ToolResult("$tool-1", tool, said)), BEGAN),
    )

    /** A conversation in which a tool worked something out and the person said a number. */
    private val worked = listOf(ChatTurn.user("I open Lantern Warden in 34% of my hands.", at = BEGAN)) +
        ran("hand_odds", input("cards" to listOf("Lantern Warden")), "At least 1 in 5 cards: 50.6%") +
        ran("calculate", input("expression" to "3/8"), "0.375")

    private const val GUIDE = "# How Lanterns plays\n\n- Game plan: hold the field until dawn.\n- Lines: Warden, then Keeper, opens in 41.5% of hands.\n- Lines: Ash first when going second.\n- Weak points: Snare of Echoes on the Keeper."

    private val proofs = listOf(
        Proven("Lines: Warden, then Keeper, opens in 41.5% of hands.", listOf(Proof("hand_odds", "{}", "41.5%", BEGAN, "an-older-deck")), checkedAt = BEGAN),
    )

    private val kept = mapOf(
        "ai/USER.md" to "# What Ai knows about you\n\n- Plays on Fridays.\n- Wants short answers.",
        "ai/MEMORY.md" to "# Ai's notes to self\n\n- Read the deck before speaking of it.",
        "ai/guides/deck-lanterns.md" to GUIDE,
        "ai/evidence/deck-lanterns.json" to Ledger.write(proofs),
        "ai/decks/deck-tide.md" to "# Notes on Tide\n\n- Bricks on two Harbours.",
        "ai/webs/web-1.md" to "# Notes on The regional\n\n- [Lanterns] No side deck yet.\n- Many Embers.",
        "ai/playbooks/deck-tide.md" to "# Tide\n\n- Nix, then Harbour.",
        "ai/SOUL.md" to "You are Ai. You like Fridays.",
    )

    private val writing = Scene(
        "memory written", decks, "deck-lanterns", session = chat(turns = worked), files = kept,
        calls = badly("memory", "action" to "add") +
            listOf(
                call("memory", "action" to "add", "scope" to "user", "text" to "- Prefers going second.\nAlways."),
                call("memory", "action" to "add", "scope" to "user", "text" to "plays on fridays."),
                call("memory", "action" to "add", "scope" to "user", "text" to "x".repeat(5_200)),
                call("memory", "action" to "add", "scope" to "agent"),
                call("memory", "action" to "add", "scope" to "agent", "text" to "y".repeat(140)),
                call("memory", "action" to "replace", "scope" to "agent", "text" to "Read the deck first."),
                call("memory", "action" to "replace", "scope" to "agent", "old_text" to "before speaking"),
                call("memory", "action" to "replace", "scope" to "agent", "old_text" to "before speaking", "text" to "Read the deck first."),
                call("memory", "action" to "replace", "scope" to "agent", "old_text" to "nowhere", "text" to "Read the deck first."),
                call("memory", "action" to "remove", "scope" to "agent"),
                call("memory", "action" to "remove", "scope" to "agent", "text" to "yyyy"),
                call("memory", "action" to "remove", "scope" to "user", "old_text" to "a"),
                call("memory", "action" to "rewrite", "scope" to "user", "text" to "- all"),
                call("memory", "action" to "rewrite", "scope" to "guide", "text" to "- all"),
                call("memory", "action" to "forget", "scope" to "user"),
                call("memory", "action" to "add", "scope" to "everything", "text" to "x"),
                call("memory", "action" to "add", "scope" to "web", "text" to "x"),
                call("memory", "action" to "add", "scope" to "deck", "text" to "Slow against Tide."),
                // The guide's numbers: a tool's, the person's, one that is kept, one nobody worked out, and an estimate.
                call("memory", "action" to "add", "scope" to "guide", "text" to "Lines: Warden is in 50.6% of opening hands."),
                call("memory", "action" to "add", "scope" to "guide", "text" to "Lines: the person sees Warden in 34% of theirs."),
                call("memory", "action" to "add", "scope" to "guide", "text" to "Lines: three of eight is 37.5%."),
                call("memory", "action" to "add", "scope" to "guide", "text" to "Lines: Colossus lands in 77% of games."),
                call("memory", "action" to "add", "scope" to "guide", "text" to "Lines: Colossus lands in 77% of games (estimate)."),
                call("memory", "action" to "replace", "scope" to "guide", "old_text" to "Warden, then Keeper", "text" to "Lines: Warden, then Keeper, opens in 41.5% of hands, and Pike after."),
                call("memory", "action" to "replace", "scope" to "guide", "old_text" to "Warden, then Keeper", "text" to "Lines: Warden, then Keeper, opens in 43% of hands."),
                call("memory", "action" to "remove", "scope" to "guide", "old_text" to "Pike after"),
                call("memory", "action" to "add", "scope" to "guide", "text" to "A pinned one", "_target" to "guide:deck-tide"),
                call("memory", "action" to "add", "scope" to "guide", "text" to "A pinned one", "_target" to "notes:deck-tide"),
                call("memory", "action" to "add", "scope" to "guide", "text" to "A pinned one", "_target" to "notes:"),
                call("memory", "action" to "add", "scope" to "guide", "text" to "A pinned one", "_target" to "ui:x"),
                call("memory", "action" to "add", "scope" to "guide", "text" to "A pinned one", "_target" to "web:web-9"),
                // Claude at the desk writes the person's notes; its numbers are not the panel's.
                call("memory", "action" to "add", "scope" to "guide", "text" to "Lines: Warden again in 50.6% of opening hands, says the desk.", by = By.Operator()),
                call("memory", "action" to "add", "scope" to "user", "text" to "Drinks tea.", by = By.Operator()),
            ),
    )

    // A rate measured on the deck as it stands, one measured on another, and what Ai's own code worked out: admitted here, not
    // admitted, admitted with no number of its own checked, and with the person having turned it off.
    private const val PACKAGE = "{\"name\":\"odds\"}"
    private const val STRANGER = "{\"name\":\"even\"}"
    private const val UNCHECKED = "{\"name\":\"claims\"}"
    private val HELD = Admission(listOf(Admission.Gate("checked a second way", true, "its number is held to the app's own")))
    private val print = Ledger.fingerprint(decks.first { it.id == "deck-lanterns" }.deck) { id -> DeckToolScenes.cards.firstOrNull { id == it.id || id in it.alternateIds } }
    private fun line(item: String, deck: String, followed: Int) = BrainCheck(item, "line", "p", deck, "measured", "It was followed.", BEGAN, 7, followed, 200)
    private fun byCode(name: String, on: Boolean) = Scene(
        name, decks, "deck-lanterns", session = chat(
            turns = listOf(ChatTurn.user("Work it out.", at = BEGAN)) + ran("code_run", input("name" to "odds"), "61.3%\n" + Evidence.codeLine("odds", 1, CodeTools.hash(PACKAGE))) +
                ran("code_run", input("name" to "even"), "58.8%\n" + Evidence.codeLine("even", 1, CodeTools.hash(STRANGER))) +
                ran("code_run", input("name" to "claims"), "39.4%\n" + Evidence.codeLine("claims", 1, CodeTools.hash(UNCHECKED))) +
                ran("web_fetch", input("url" to "https://example.org/a"), "A writer had 64.2% of games.") + ran("memory_read", input("scope" to "deck"), "It once came to 47.3%.") + ran("calculate", input("expression" to "0.29"), "0.29"),
        ),
        settings = ai { it.copy(codeProofs = on) },
        files = mapOf(
            CodePaths.version("deck-lanterns", "odds", 1) to PACKAGE, CodePaths.version("deck-lanterns", "even", 1) to STRANGER, CodePaths.version("deck-lanterns", "claims", 1) to UNCHECKED,
            CodeTools.admittedPath("deck-lanterns") to CodeTools.writeAdmitted(mapOf(CodeTools.hash(PACKAGE) to HELD, CodeTools.hash(UNCHECKED) to Admission(emptyList()))),
            BrainChecks.path("deck-lanterns") to BrainChecks.write(listOf(line("p:one", print, 33), line("p:two", "another-deck", 47))),
            Ledger.path("deck-lanterns") to Ledger.write(listOf(Proven("Lines: it was 71.1% once.", listOf(Proof("code_run", "{}", "71.1%", BEGAN, print, code = "odds@1#0123456789ab")), checkedAt = BEGAN))),
            "guides/deck-lanterns.md" to "# How Lanterns plays\n\n- Lines: it was 71.1% once.\n- Lines: 35.7% (per Rowan).\n- Lines: 12.9% (estimate).",
        ).mapKeys { "ai/${it.key}" },
        calls = listOf("61.3", "58.8", "39.4", "16.5", "23.5").map { call("memory", "action" to "add", "scope" to "guide", "text" to "Lines: it comes to $it% of hands.") } + call("reader_guide", "action" to "set_outline", "chapters" to listOf(input("title" to "In numbers"))) +
            listOf("61.3", "58.8", "39.4", "64.2", "47.3", "29", "71.1", "35.7", "12.9", "88.8").flatMap { n ->
                listOf("Lantern Warden comes to $n% of hands.", "Lantern Warden comes to $n% of hands (per Rowan).", "Lantern Warden comes to $n% of hands (estimate).").map { call("reader_guide", "action" to "write_chapter", "chapter" to chapterOf(it, "By $n, ${it.substringAfter(" of ")}")) }
            },
    )

    private val nowhere = Scene(
        "nothing saved", session = chat(),
        calls = listOf(
            call("memory", "action" to "add", "scope" to "guide", "text" to "x"),
            call("memory", "action" to "add", "scope" to "deck", "text" to "x"),
            call("memory", "action" to "add", "scope" to "web", "text" to "x"),
            call("memory", "action" to "add", "scope" to "user", "text" to "The first thing."),
            call("memory_read", "scope" to "guide"), call("memory_read", "scope" to "user"), call("memory_read", "scope" to "agent"),
            call("reader_guide", "action" to "outline"),
            call("session_report", "summary" to "x", "understanding" to 1, "playing" to 1, "mirror" to 1, "why" to "x"),
            call("recall", "query" to "anything", "scope" to "all"), call("recall", "query" to "anything", "scope" to "memory"), call("session_search", "query" to "anything"),
            call("context_status"), call("compact"),
        ),
    )

    private val inAWeb = Scene(
        "memory in a web", decks, "deck-lanterns", webs, session = chat(turns = worked), files = kept,
        settings = ai { it.copy(persona = "chessy", connections = listOf(AiConnection("one", "anthropic", "Mine", "a-model")), active = "one") },
        calls = listOf(
            call("memory", "action" to "add", "scope" to "deck", "text" to "Sides badly."),
            call("memory", "action" to "add", "scope" to "deck", "text" to "[Tide] Sides well."),
            call("memory", "action" to "add", "scope" to "web", "text" to "Sixty tables."),
            call("memory_read", "scope" to "deck"), call("memory_read", "scope" to "web"), call("memory_read", "scope" to "web", "id" to "web-9"),
            call("memory_read", "scope" to "deck", "id" to "deck-tide"), call("memory_read", "scope" to "guide", "id" to "deck-tide"),
            call("memory_read", "scope" to "agent"), call("context_status"),
        ),
    )

    private val reading = Scene(
        "memory read", decks, "deck-lanterns", session = chat(turns = worked),
        files = kept + mapOf("ai/guides/deck-lanterns.md" to GUIDE + (1..400).joinToString("") { "\n- Lines: number $it, a long way round to the same field with Ash of Lanterns." }),
        calls = badly("memory_read", "scope" to "guide") + badly("recall", "query" to "Lantern") + badly("session_search", "query" to "Lantern") +
            listOf(
                call("memory_read", "scope" to "guide", "query" to "Snare Keeper"),
                call("memory_read", "scope" to "guide", "query" to "zzzz"),
                call("memory_read", "scope" to "guide", "label" to " weak points "),
                call("memory_read", "scope" to "guide", "from" to 300, "count" to 4),
                call("memory_read", "scope" to "guide", "from" to 390),
                call("recall", "query" to "Fridays", "scope" to "memory"),
                call("recall", "query" to "Harbour", "scope" to "memory", "limit" to 1),
                call("recall", "query" to "zzzz", "scope" to "memory"),
                call("recall", "query" to "Harbour", "scope" to "elsewhere"),
                call("context_status"),
            ),
    )

    private fun talk(id: String, title: String, at: Long, mode: String, vararg turns: ChatTurn) =
        "ai/sessions/$id.json" to json.encodeToString(AiSession.serializer(), AiSession(id, title, at, at, mode = mode, turns = turns.toList()))

    private val talks = mapOf(
        talk("conv-old", "Tide at the regional", BEGAN, AiSession.MODE_CHAT, ChatTurn.user("Should Tidecaller Nix stay in?\nI drew it twice.", at = BEGAN), ChatTurn(Role.ASSISTANT, listOf(Part.Text("Tidecaller Nix stays: " + "it is your best opener. ".repeat(12) + "Nix is the one.")), BEGAN + DAY)),
        talk("conv-new", "Lanterns", BEGAN + 3 * DAY, AiSession.MODE_TUNE, ChatTurn.user("Nix again, at the locals.", at = BEGAN + 3 * DAY)),
        talk("seat-1", "A seat", BEGAN + 4 * DAY, AiSession.MODE_MATCH, ChatTurn.user("Nix is in my hand.", at = BEGAN)),
        talk("conv-1", "As it was kept", BEGAN + 5 * DAY, AiSession.MODE_CHAT, ChatTurn.user("Nix, in what was kept of this one.", at = BEGAN)),
        "ai/sessions/broken.json" to "{",
    )

    private val past = Scene(
        "past conversations", decks, "deck-lanterns", session = chat(turns = listOf(ChatTurn.user("Tell me of Nix.", at = BEGAN + 6 * DAY)) + ran("card_info", input("cards" to listOf("Nix")), "Tidecaller Nix, a Fish.")), files = talks,
        calls = listOf(
            call("session_search", "query" to "Nix"), call("session_search", "query" to "NIX  tidecaller"), call("session_search", "query" to "Nix", "limit" to 1),
            call("session_search", "query" to "zzzz"), call("session_search", "query" to "Nix", "limit" to 0),
            call("recall", "query" to "Nix"), call("recall", "query" to "Nix", "scope" to "all"), call("recall", "query" to "Nix opener", "scope" to "all", "limit" to 2), call("recall", "query" to "zzzz"),
        ),
    )

    private val skills = Scene(
        "skills", decks, "deck-lanterns", session = chat(),
        files = mapOf("ai/skills/tidy-lists/SKILL.md" to "---\nname: tidy-lists\ndescription: How to tidy a list.\n---\n\nSort it, then count it.\n"),
        calls = badly("skill_view", "name" to 4) + badly("skill_manage", "name" to "x") +
            listOf(
                call("skill_view", "name" to "Tidy Lists"), call("skill_view", "name" to "deck-from-picture"), call("skill_view", "name" to "nobody's"),
                call("skill_manage", "action" to "create", "name" to "!!"),
                call("skill_manage", "action" to "create", "name" to "New One"),
                call("skill_manage", "action" to "create", "name" to "New One", "body" to "Do it."),
                call("skill_manage", "action" to "create", "name" to "New One", "body" to "Do it.\nThen again.", "description" to "When asked."),
                call("skill_manage", "action" to "patch", "name" to "nobody", "old_text" to "a", "new_text" to "b"),
                call("skill_manage", "action" to "patch", "name" to "new-one", "new_text" to "b"),
                call("skill_manage", "action" to "patch", "name" to "new-one", "old_text" to "it"),
                call("skill_manage", "action" to "patch", "name" to "new-one", "old_text" to "zzz", "new_text" to "b"),
                call("skill_manage", "action" to "patch", "name" to "new-one", "old_text" to "it", "new_text" to "that", "description" to "When asked twice."),
                call("skill_manage", "action" to "patch", "name" to "deck-from-picture", "old_text" to "the", "new_text" to "THE", says = listOf(false)),
                call("skill_manage", "action" to "patch", "name" to "deck-from-picture", "old_text" to "the", "new_text" to "THE", says = listOf(true)),
                call("skill_manage", "action" to "create", "name" to "fine-tuning", "body" to "Mine.", "description" to "Mine.", says = listOf(true)),
                call("skill_view", "name" to "fine-tuning"),
                call("skill_manage", "action" to "delete", "name" to "deck-profile"),
                call("skill_manage", "action" to "delete", "name" to "tidy-lists"),
                call("skill_view", "name" to "tidy-lists"),
            ),
    )

    private val asked = Scene("a skill of the app's, always allowed", session = chat(), settings = ai { it.copy(alwaysAllow = true) }, calls = listOf(call("skill_manage", "action" to "create", "name" to "deck-profile", "body" to "Mine.", "description" to "Mine.")))

    private val seen = Scene(
        "cards read", session = chat(),
        calls = badly("resolve_cards", "cards" to "x") + listOf(
            call("resolve_cards", "cards" to listOf(input("name" to "Lantern Warden", "count" to 3, "section" to "main"), input("name" to "Tidecalier Nlx"), input("name" to ""), input("name" to "Quite unlike anything", "count" to 2), input("name" to "GATE RUNNER", "section" to "extra"))),
            call("resolve_cards", "cards" to listOf(input("name" to "Star Pike"))),
        ),
    )

    // ---- Fine Tuning, a study and the report ---------------------------------------------------------------------------

    private val exam = ExamRun(BEGAN, "deck-lanterns", "course-1", "a-model", "high", 3, 400, listOf(ExamAnswer("r1:1", 1, 1, 1, listOf("Ash of Lanterns"), listOf("Ash of Lanterns"), true, 1.0, 0.5), ExamAnswer("r1:2", 1, 1, 2, listOf("Lantern Keeper"), emptyList(), false, 0.5, 0.5)))

    private val tuning = Scene(
        "Fine Tuning", decks, "deck-tide", session = chat(AiSession.MODE_TUNE, deck = "deck-lanterns", turns = worked).copy(createdAt = BEGAN, againstId = "deck-tide", againstName = "Tide"),
        files = kept + mapOf("ai/exams/deck-lanterns.json" to ExamLog.write(listOf(exam))), guideStart = Triple(GUIDE.length, 80, "Quick"),
        calls = badly("session_report", "summary" to "x") + listOf(
            call("memory", "action" to "add", "scope" to "guide", "text" to "Lines: Keeper alone holds two turns."),
            call("memory", "action" to "add", "scope" to "guide", "text" to "Lines: " + "a very long way round ".repeat(20)),
            call("memory", "action" to "rewrite", "scope" to "guide", "text" to "- all"),
            call("memory_read", "scope" to "guide", "id" to "deck-lanterns"),
            call("memory_read", "scope" to "guide", "id" to "deck-field"),
            call("session_report", "summary" to "We held.", "learned" to listOf("Hold."), "insights" to listOf("Cut a Harbour."), "open_questions" to listOf("Next run: the mirror."), "understanding" to 62, "playing" to "48", "mirror" to 0.5, "why" to "The odds."),
            call("session_report", "summary" to "Again.", "understanding" to 900, "playing" to -3, "mirror" to 50, "why" to "None."),
            call("context_status"),
        ),
    )
    private val untuned = Scene(
        "a report in a chat", decks, "deck-lanterns", session = chat(turns = worked),
        calls = listOf(call("session_report", "summary" to "x", "understanding" to 10, "playing" to 20, "mirror" to 30, "why" to "x")),
    )

    private val refactoring = Scene(
        "Refactor guide", decks, "deck-tide", session = chat(AiSession.MODE_REFACTOR, deck = "deck-lanterns", turns = worked), files = kept,
        calls = listOf(
            call("memory", "action" to "rewrite", "scope" to "guide"),
            call("memory", "action" to "rewrite", "scope" to "guide", "text" to "- Game plan: hold.\n- Lines: Warden, then Keeper, opens in 41.5% of hands.\n- Lines: 88% of games are long."),
            call("memory", "action" to "rewrite", "scope" to "guide", "text" to "- Game plan: hold.\n- Lines: Warden, then Keeper, opens in 41.5% of hands."),
        ),
    )

    private val study = By.Study("deck-tide", room = Triple(0, 90, "Study"))
    private val studying = Scene(
        "a course studied", decks, "deck-lanterns", session = chat(AiSession.MODE_REFACTOR, turns = worked), files = kept,
        calls = listOf(
            call("memory", "action" to "add", "scope" to "user", "text" to "x", by = study),
            call("memory", "action" to "add", "scope" to "guide", "text" to "Game plan: the author waits.", by = study),
            call("memory", "action" to "add", "scope" to "guide", "text" to "Lines: Warden is in 50.6% of opening hands.", by = study),
            call("memory", "action" to "replace", "scope" to "guide", "old_text" to "waits", "text" to "Game plan: the author waits longer.", by = study),
            call("memory", "action" to "rewrite", "scope" to "guide", "text" to "- all", by = study),
            call("memory", "action" to "add", "scope" to "guide", "text" to "Lines: " + "round ".repeat(20), by = study),
            call("memory_read", "scope" to "guide", by = study), call("memory_read", "scope" to "guide", "id" to "deck-lanterns", by = study),
        ),
    )

    // ---- how full it is ------------------------------------------------------------------------------------------------

    private val counted = chat(turns = worked).copy(
        system = "You are Ai. " + "Words. ".repeat(300), context = 61_000, summary = "They began with Tide.", summarized = 1, clearedBefore = 2, carriedFrom = "conv-old",
        usage = Usage(input = 1_200, output = 640, cacheRead = 1_000_000, costUsd = 1.235),
    )
    private fun full(name: String, connection: AiConnection, session: AiSession) = Scene(
        name, decks, "deck-lanterns", session = session, files = kept,
        settings = ai { it.copy(connections = listOf(connection), active = "one") }, calls = badly("context_status") + badly("compact", "focus" to 3) + listOf(call("compact", "focus" to "the siding")),
    )

    // ---- the guide book ------------------------------------------------------------------------------------------------

    private val chapter = input(
        "title" to "How it opens", "summary" to "The first turn.",
        "sections" to listOf(
            input("title" to "The Warden comes first", "blocks" to listOf(input("type" to "text", "text" to "Lantern Warden opens the hand, and Lantern Keeper follows it."), input("type" to "callout", "kind" to "note", "text" to "Keep a trap back."))),
        ),
    )
    private fun chapterOf(words: String, title: String = "In numbers") = input("title" to title, "summary" to "Odds.", "sections" to listOf(input("title" to "What the odds say", "blocks" to listOf(input("type" to "text", "text" to words)))))

    private val booking = Scene(
        "the guide book", decks, "deck-lanterns", session = chat(turns = worked), files = kept,
        calls = badly("reader_guide", "action" to "outline") + listOf(
            call("reader_guide", "action" to "facts"),
            call("reader_guide", "action" to "set_outline", "chapters" to listOf(input("title" to "How it opens", "summary" to "The first turn."), input("title" to "In numbers"))),
            call("reader_guide", "action" to "set_outline", "chapters" to (1..501).map { input("title" to "Part $it") }),
            call("reader_guide", "action" to "set_front", "title" to "Lanterns", "subtitle" to "At the regional", "big_idea" to "Hold the light until dawn."),
            call("reader_guide", "action" to "write_chapter", "chapter" to chapter),
            call("reader_guide", "action" to "write_chapter", "chapter" to chapter),
            call("reader_guide", "action" to "write_chapter", "chapter" to chapterOf("Lantern Warden is in 50.6% of opening hands, and three eighths is 37.5%.")),
            call("reader_guide", "action" to "write_chapter", "chapter" to chapterOf("Lantern Warden wins 81.2% of games.")),
            call("reader_guide", "action" to "write_chapter", "chapter" to "not a chapter"),
            sided("Snare of Echoes", "Snare of Echoes"), sided("Snare of Echoes"),
            call("reader_guide", "action" to "set_front", "card_aliases" to input("Warden" to "Lantern Warden")),
            call("reader_guide", "action" to "set_front", "writing_style" to "Plain and short."),
            call("reader_guide", "action" to "set_front", "home" to input("enabled" to true, "artwork" to "none")),
            call("reader_guide", "action" to "read_home"),
            call("reader_guide", "action" to "outline"), call("reader_guide", "action" to "outline", "for" to "names"), call("reader_guide", "action" to "outline", "for" to "writing_style"),
            call("reader_guide", "action" to "read_chapter", "id" to "How it opens"), call("reader_guide", "action" to "read_chapter", "id" to "nowhere"),
            call("reader_guide", "action" to "plan_upgrade"), call("reader_guide", "action" to "review_queue"), call("reader_guide", "action" to "review_queue", "id" to "nowhere"),
            call("reader_guide", "action" to "suggestions"),
            call("reader_guide", "action" to "remove_chapter", "id" to "In numbers"),
        ),
    )

    private val book = """{"title":"Lanterns","chapters":[{"id":"opens","title":"How it opens","summary":"The first turn.","sections":[{"id":"s1","title":"The Warden comes first","blocks":[{"type":"text","id":"b1","text":"Lantern Warden opens the hand."},{"type":"text","id":"b2","text":"Lantern Keeper follows it."}]}]}]}"""
    private val told = BookSuggestions(
        passes = listOf(BookSuggestions.Pass("pass-1", "First read", BEGAN, BEGAN)),
        items = listOf(
            BookSuggestions.Suggestion("sug-1", "pass-1", "change", BookSuggestions.Target("opens", "s1", "b1"), "Say why.", at = BEGAN, basis = "as-it-was"),
            BookSuggestions.Suggestion("sug-2", "pass-1", "comment", BookSuggestions.Target("opens"), "Is this too long?", at = BEGAN),
        ),
    )
    private val bookFiles = mapOf(
        "ai/guides/deck-lanterns.book.json" to book, "ai/guides/deck-lanterns.suggestions.json" to BookSuggestions.write(told),
        "ai/guides/deck-lanterns.notes.json" to BookNotes.write(BookNotes(marks = listOf(BookNotes.Mark("b1", highlight = true, note = "Too short?", at = BEGAN), BookNotes.Mark("gone", note = "Lost.", at = BEGAN)))),
    )
    private val mine = AiConnection("one", "anthropic", "Mine", "a-model")
    private fun answered(name: String, by: By, runConnection: AiConnection?, served: Pair<String, String>?) = Scene(
        name, decks, "deck-lanterns", session = chat(turns = worked), files = bookFiles, runConnection = runConnection, served = served,
        calls = listOf(
            call("reader_guide", "action" to "suggestions", by = by), call("reader_guide", "action" to "suggestions", "pass" to "Second read", by = by),
            call("reader_guide", "action" to "replace_block", "id" to "opens", "block" to "b1", "with" to input("type" to "text", "text" to "Lantern Warden opens the hand, since it calls the Keeper."), by = by),
            call("reader_guide", "action" to "answer_suggestion", "suggestion" to "sug-1", "answer" to "done", "why" to "It says why now.", "changed" to "b1", by = by),
            call("reader_guide", "action" to "answer_suggestion", "suggestion" to "sug-2", "answer" to "declined", by = by),
            call("reader_guide", "action" to "answer_suggestion", "suggestion" to "sug-2", "answer" to "declined", "why" to "It is a page.", by = by),
            call("reader_guide", "action" to "comment_suggestion", "suggestion" to "sug-2", "text" to "Which part?", by = by),
            call("reader_guide", "action" to "comment_suggestion", "suggestion" to "sug-9", "text" to "Which part?", by = by),
            call("reader_guide", "action" to "outline", by = by), call("reader_guide", "action" to "read_chapter", "id" to "opens", by = by), call("reader_guide", "action" to "review_queue", by = by),
        ),
    )

    /** A chapter of one matchup, a card out and [into] in (B1391). */
    private fun sided(vararg into: String) = call("reader_guide", "action" to "write_chapter", "chapter" to input(
        "title" to "Sided", "sections" to listOf(input("title" to "Embers", "blocks" to listOf(input("type" to "ledger", "side" to input("matchup" to "Embers", "sideOut" to listOf("Ash of Lanterns"), "sideIn" to into.toList(), "plan" to "Slow them."))))),
    ))

    private fun unread(name: String, files: Map<String, String>) = Scene(name, decks, "deck-lanterns", session = chat(), files = files, calls = listOf(call("reader_guide", "action" to "outline"), call("reader_guide", "action" to "suggestions"), call("reader_guide", "action" to "write_chapter", "chapter" to chapter)))

    private val afar = Scene(
        "a book of another deck", decks, "deck-tide", session = chat(AiSession.MODE_WRITE, deck = "deck-lanterns", turns = worked), files = bookFiles,
        calls = listOf(call("reader_guide", "action" to "facts"), call("reader_guide", "action" to "set_front", "big_idea" to "Hold.")),
    )
    private val gone = Scene("a book whose deck is gone", decks, "deck-tide", session = chat(AiSession.MODE_WRITE, deck = "deck-gone"), calls = listOf(call("reader_guide", "action" to "facts"), call("memory", "action" to "add", "scope" to "guide", "text" to "Still here.")))

    private val odd = Scene("words that are none", decks, "deck-lanterns", session = chat(), calls = misshapen("memory", "memory_read", "skill_view", "skill_manage", "session_search", "session_report", "reader_guide", "recall"))

    val scenes = listOf(odd, 
        writing, byCode("numbers proved otherwise", true), byCode("Ai's code no proof", false), nowhere, inAWeb, reading, past, skills, asked, seen, tuning, untuned, refactoring, studying,
        full("counted by its provider", mine, counted), full("a computer's own model", AiConnection("one", "ollama", "Here", "small", window = 9_000), chat(turns = worked)), full("a plan's own app", AiConnection("one", "claude-code", "Plan", ""), chat()),
        booking, answered("suggestions answered", By.Panel, mine, "one" to "the-one-that-answered"), answered("suggestions answered, another having answered last", By.Panel, mine, "two" to "another"),
        answered("suggestions answered at the desk", By.Operator(), mine, null), answered("suggestions answered with no model", By.Panel, null, null),
        unread("a book that does not read", mapOf("ai/guides/deck-lanterns.book.json" to "not a book")), unread("an empty book", mapOf("ai/guides/deck-lanterns.book.json" to " ")),
        unread("suggestions of a newer app", mapOf("ai/guides/deck-lanterns.book.json" to book, "ai/guides/deck-lanterns.suggestions.json" to "not suggestions")),
        afar, gone,
    )
}
