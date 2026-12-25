package com.kaiharimoto.mastertool.core.ai

import com.kaiharimoto.mastertool.core.ai.check.FactCheck
import kotlinx.serialization.EncodeDefault
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.Transient
import kotlinx.serialization.json.JsonObject

/**
 * The conversation with Ai, in the app's own words — not any provider's. Each
 * backend translates it on the way out and back; the chat panel and the saved
 * sessions read only this.
 *
 * **Append-only.** A turn once added is never edited: prompt caching and the
 * newest models' preserved thinking both check that the history they are sent
 * is the history they wrote. What changes (the page, the open deck, a memory
 * written) goes in as a later [Part.Context], never as an edit to an earlier turn.
 */
@Serializable
enum class Role { USER, ASSISTANT }

@Serializable
sealed interface Part {
    /** Words, the person's or Ai's. */
    @Serializable
    @SerialName("text")
    data class Text(val text: String) : Part

    /**
     * What the app is showing, written by the app into a user turn (the page, the
     * open deck, the memory in scope). Sent to the model, drawn faintly or not at all.
     */
    @Serializable
    @SerialName("context")
    data class Context(val text: String) : Part

    /** Ai asking the app to do something (a tool call). */
    @Serializable
    @SerialName("tool_use")
    data class ToolUse(
        val id: String,
        val name: String,
        val input: JsonObject,
        /**
         * Keys the provider put on this call beyond the standard ones (provider mix, 2026-12: Gemini's thought signature),
         * merged across the stream's pieces, sent back verbatim on this same call to that kind of provider only ([extraFrom],
         * a `WireDialect`). Null for every other call and for calls written before this build.
         */
        val extra: JsonObject? = null,
        val extraFrom: String = "",
    ) : Part

    /** What the app answered, in a user turn. */
    @Serializable
    @SerialName("tool_result")
    data class ToolResult(
        val id: String,
        val name: String,
        val content: String,
        val isError: Boolean = false,
        /** What the chat shows for it, in words ("Added 3 Ash Blossom"); the model reads [content]. */
        val summary: String = "",
        /**
         * Pictures the answer brings (1.1.x, `present_view`'s slide for a model that sees): never stored on the
         * result — [AgentLoop] puts them in the same turn, after every result, as [Image] parts of their own.
         */
        @Transient val pictures: List<Image> = emptyList(),
        /**
         * Words the person queued while Ai worked, read with this result (2026-12, `QueuedWords`): kept apart from
         * [content], which stays the tool's own answer, and added to it on the wire. Never written when empty; an older
         * build ignores the key, so its results turn stays all results and is never cut or drawn as the person's.
         */
        @EncodeDefault(EncodeDefault.Mode.NEVER) val queued: List<String> = emptyList(),
    ) : Part {
        /** What the model is sent for it: [content], then the person's [queued] words, each led by [QueuedWords.LEAD]. */
        val sent: String get() = QueuedWords.appended(content, queued)
    }

    /**
     * A line of what happened, for the chat alone and never sent: a tool a CLI called
     * through the app's MCP server, whose traffic is the CLI's own history, not ours.
     */
    @Serializable
    @SerialName("activity")
    data class Activity(val name: String, val summary: String, val isError: Boolean = false) : Part

    /**
     * A provider's own blocks, kept byte for byte so they can be sent back exactly
     * as they came (an Anthropic assistant turn's thinking blocks, which the newest
     * models refuse to read if they were changed). Only the backend of [provider]
     * reads [json]; everyone else reads the turn's other parts.
     */
    @Serializable
    @SerialName("opaque")
    data class Opaque(val provider: String, val json: String) : Part

    /**
     * What the model thought before answering, as far as its provider shows it (1.0.47,
     * kai: "the AI should think out loud at least partially so the user can also learn
     * with it"). For the chat alone: never sent back as words — Anthropic's own thinking
     * blocks travel in [Opaque], untouched.
     */
    @Serializable
    @SerialName("reasoning")
    data class Reasoning(val text: String) : Part

    /**
     * A picture the person showed Ai (1.0.55, kai: "enable … image input"): a screenshot of a
     * decklist, a card, a board. The bytes live in a file of their own under Ai's folder
     * ([file], relative to it), never in the saved conversation, so the list of conversations
     * stays quick to read. [data] is the picture in base64, put in by the app just before a
     * turn is sent and never saved; a wire that finds it missing says a picture was lost.
     */
    @Serializable
    @SerialName("image")
    data class Image(
        val file: String,
        val mime: String,
        val width: Int = 0,
        val height: Int = 0,
        @Transient val data: String? = null,
    ) : Part {
        /** A picture's description in words, for the wires that cannot send one. */
        val missing: String get() = "[A picture was attached here, but it could not be read.]"

        companion object {
            /** Roughly what a picture costs a model's window, in characters (about 1,600 tokens). */
            const val WEIGHT = 6_400
        }
    }
}

@Serializable
data class ChatTurn(
    val role: Role,
    val parts: List<Part>,
    /** When it was added, epoch ms. */
    val at: Long = 0,
    /**
     * Which kind of OpenAI-compatible provider wrote this turn (`WireDialect`; provider mix, 2026-12), when it is one whose
     * own fields must go back to it: [reasoning] for DeepSeek, [extra] for Gemini. Empty for every other turn.
     */
    val wireFrom: String = "",
    /** The reasoning the provider sent apart from the answer (DeepSeek's `reasoning_content`), sent back to it alone. */
    val reasoning: String? = null,
    /** Keys the provider put on the message beyond the standard ones, sent back verbatim to it alone. */
    val extra: JsonObject? = null,
    /**
     * Who spoke a user turn when it was not the person (`docs/operator/REDTEAM.md`, S1): [OperatorWords.BY] for Claude at the
     * desk, working for the person from outside the app. Empty for the person, and for every turn written before this build.
     * Such a turn's words are never [personWords]: never "the person said", never evidence. Never written when empty, and an
     * older build ignores the key (its words then carry [OperatorWords.LEAD], so any reader still sees who spoke).
     */
    @EncodeDefault(EncodeDefault.Mode.NEVER) val by: String = "",
    /**
     * A command-line app has begun on this message (B470): its own conversation holds it, and it may have carried it out, so it
     * is never sent to it again. Written only when so; an older build passes it over.
     */
    @EncodeDefault(EncodeDefault.Mode.NEVER) val taken: Boolean = false,
) {
    /** The words of the turn, context and tool traffic left out. */
    val text: String get() = parts.filterIsInstance<Part.Text>().joinToString("\n\n") { it.text }

    val images: List<Part.Image> get() = parts.filterIsInstance<Part.Image>()

    val toolUses: List<Part.ToolUse> get() = parts.filterIsInstance<Part.ToolUse>()
    val toolResults: List<Part.ToolResult> get() = parts.filterIsInstance<Part.ToolResult>()

    /**
     * A turn of tool results, and the pictures that came with them ([AgentLoop] puts those after the results): the app
     * answering, not the person speaking. With a picture in it such a turn was taken for the person's (B217).
     */
    val isToolResults: Boolean
        get() = role == Role.USER && parts.any { it is Part.ToolResult } && parts.all { it is Part.ToolResult || it is Part.Image }

    /**
     * The person's own words in this turn (2026-12): a message's words, and words they queued while Ai worked — those a
     * results turn carries ([Part.ToolResult.queued]) and those a command-line app read mid-run ([QueuedWords.LEAD]
     * stripped). Context, tool answers and Ai's words are never here. The one reader of "what the person said" in a turn.
     */
    val personWords: List<String>
        get() = if (role != Role.USER || by.isNotEmpty()) emptyList() else parts.flatMap { p ->
            when (p) {
                is Part.Text -> if (OperatorWords.isLed(p.text)) emptyList() else listOf(QueuedWords.of(p) ?: p.text)
                is Part.ToolResult -> p.queued
                else -> emptyList()
            }
        }.filter { it.isNotBlank() }

    /** [personWords] as one text. */
    val personText: String get() = personWords.joinToString("\n\n")

    /** Whether any of the person's words here were queued while Ai worked. */
    val hasQueued: Boolean get() = parts.any { (it is Part.ToolResult && it.queued.isNotEmpty()) || QueuedWords.of(it) != null }

    companion object {
        fun user(text: String, context: String? = null, at: Long = 0, images: List<Part.Image> = emptyList()) = ChatTurn(
            Role.USER,
            buildList {
                if (!context.isNullOrBlank()) add(Part.Context(context))
                addAll(images)
                if (text.isNotBlank() || images.isEmpty()) add(Part.Text(text))
            },
            at,
        )

        fun assistant(text: String, at: Long = 0) = ChatTurn(Role.ASSISTANT, listOf(Part.Text(text)), at)
    }
}

/** Tokens spent, when the provider says. */
@Serializable
data class Usage(
    val input: Long = 0,
    val output: Long = 0,
    val cacheRead: Long = 0,
    val cacheWrite: Long = 0,
    /** What it cost, when the provider says (the CLIs do). */
    val costUsd: Double? = null,
    /**
     * Of [read], what Anthropic's advisor read (O.3b, the review of 46658159): its calls re-read the executor's transcript,
     * which is the executor's window once, not twice. Counted in [read] and in the cost; never in [window].
     */
    val advisorRead: Long = 0,
) {
    /** What the model read, all told: the new tokens and the cached ones (1.0.56). */
    val read: Long get() = input + cacheRead + cacheWrite

    /** How full the executor's own window is: what it read, the advisor's reading left out. */
    val window: Long get() = read - advisorRead

    operator fun plus(other: Usage) = Usage(
        input + other.input,
        output + other.output,
        cacheRead + other.cacheRead,
        cacheWrite + other.cacheWrite,
        if (costUsd == null && other.costUsd == null) null else (costUsd ?: 0.0) + (other.costUsd ?: 0.0),
        advisorRead + other.advisorRead,
    )
}

/** Why a model stopped talking. */
enum class StopReason {
    END, TOOL_USE, MAX_TOKENS, REFUSAL, CANCELLED, ERROR,

    /** The provider paused a long turn of its own tools (a web search) and wants it sent back to carry on. */
    PAUSED,
}

/**
 * One conversation with Ai, as it is saved (`ai/sessions/<id>.json`): its turns, the
 * instructions it was started with — frozen, so a resumed conversation sends the very
 * same prompt and the cache still holds it — and a CLI's own session to resume.
 */
@Serializable
data class AiSession(
    val id: String,
    val title: String = "",
    val createdAt: Long = 0,
    val updatedAt: Long = 0,
    /** The connection it was held on, by id; a new connection starts a new conversation. */
    val connection: String? = null,
    val system: String = "",
    val turns: List<ChatTurn> = emptyList(),
    /** A CLI's session id, to carry on where it left off. */
    val resume: String? = null,
    /** The memory scope whose notes the conversation has already been given (`MemoryScope.path`). */
    val scopeShown: String? = null,
    /** "chat"; "tune" when the person teaches Ai a deck; "study" when Ai studies it itself (Fine Tuning). */
    val mode: String = MODE_CHAT,
    val usage: Usage = Usage(),
    /** How many of [turns] the reflection after a conversation has already read (phase 3). */
    val reflected: Int = 0,
    /**
     * The conversation's first [summarized] turns, in a model's summary (1.0.47): what is
     * sent instead of them once the conversation grew past what the model can read. The
     * turns stay here whole for the person to scroll back through.
     */
    val summary: String = "",
    val summarized: Int = 0,
    /** The deck whose guide the conversation has already been given (1.0.48). */
    val guideShown: String? = null,
    /**
     * The voice the conversation was last given (`ChessyVoice.key`: "ai", "chessy", "chessy+cat"); null in one
     * begun before Chessy had a voice, which was Ai's. A change reaches the model in the next message.
     */
    val voiceShown: String? = null,
    /**
     * How many tokens the model read in the last round (1.0.56): what the conversation weighs
     * now, as the provider counted it. 0 until it has said.
     */
    val context: Long = 0,
    /** Tool results in the turns before this one are sent cut short (1.0.56, "Clear old tool results"). */
    val clearedBefore: Int = 0,
    /** The conversation this one carries on from, when it was started fresh with a summary (1.0.56). */
    val carriedFrom: String? = null,
    /** Answers checked against the card text (1.0.58, the fact-check pass): a field, so older builds read past it. */
    val checks: List<FactCheck.Check> = emptyList(),
    /**
     * The deck a Fine Tuning conversation is about (1.0.98, the red team): its guide, report and book are that deck's
     * whatever the builder shows meanwhile. Null for a conversation about whatever is open.
     */
    val deckId: String? = null,
    val deckName: String? = null,
    /**
     * The matchup a Fine Tuning run studies besides the deck (wave 1, 2026-11): the opponent's deck in the library, by id
     * and name. What it learns is still the run's deck's; its matchup entries carry this id ([Play.againstId]).
     */
    val againstId: String? = null,
    val againstName: String? = null,
    /**
     * O.3b: the advisor model this conversation sent with its first request that offered one — set once, and the same on
     * every later request (`Advisor.offer`): a pending advisor call needs the tool, and an edited tool is a 400.
     */
    val advisor: String? = null,
) {
    /** Writing and refactoring follow the selected guide across deck switches, without the Fine Tuning report. */
    val pinsGuide: Boolean get() = deckId != null && (mode in DECK_MODES || mode == MODE_WRITE || mode == MODE_REFACTOR)

    /**
     * What the model is sent: the summary in front of the turns after it, or every turn; the
     * results of tools before [clearedBefore] cut short. A conversation started fresh from
     * another carries that one's summary in front of its first turn.
     *
     * Every call in it is answered (B456): one the app closed under has no result, and a provider refuses the whole
     * conversation for it, now and at every later message.
     */
    val sent: List<ChatTurn> get() = answered(shortened)

    private val shortened: List<ChatTurn>
        get() {
            val cleared = if (clearedBefore > 0) Compaction.prune(turns, keep = (turns.size - clearedBefore).coerceAtLeast(0), max = CLEARED) else turns
            if (summary.isBlank()) return cleared
            if (summarized <= 0 && carriedFrom == null) return cleared
            val tail = cleared.drop(summarized.coerceAtLeast(0))
            val first = tail.firstOrNull() ?: return cleared
            val note = Part.Context(
                if (summarized > 0) "Summary of the conversation before this message (the earlier turns were shortened to fit):\n$summary"
                else "Summary of an earlier conversation this one carries on from:\n$summary",
            )
            return listOf(first.copy(parts = listOf(note) + first.parts)) + tail.drop(1)
        }

    /**
     * [turns] with a result for each call that never got one, as interrupted, right after the turn that made it. A call's
     * answer is looked for in the next turn alone: a provider may give a later call an id it used before.
     */
    private fun answered(turns: List<ChatTurn>): List<ChatTurn> = buildList {
        var i = 0
        while (i < turns.size) {
            val turn = turns[i++]
            add(turn)
            if (turn.role != Role.ASSISTANT) continue
            val next = turns.getOrNull(i)?.toolResults.orEmpty()
            val missing = turn.toolUses.filter { call -> next.none { it.id == call.id } }.map { AgentLoop.unanswered(it, null, running = true, stopped = false) }
            if (missing.isEmpty()) continue
            add(if (next.isEmpty()) ChatTurn(Role.USER, missing) else turns[i++].let { it.copy(parts = missing + it.parts) })
        }
    }

    /** The person's messages the reflection has not read yet. */
    val unreflected: Int get() = turns.drop(reflected).count { it.role == Role.USER && !it.isToolResults }

    /** A title from the first thing the person said. */
    fun titled(): AiSession = if (title.isNotBlank()) this else copy(
        title = turns.firstOrNull { it.role == Role.USER && !it.isToolResults }?.let { first ->
            first.text.lineSequence().firstOrNull()?.take(60)?.trim()?.takeIf { it.isNotEmpty() }
                ?: if (first.images.isNotEmpty()) "A picture" else null
        }.orEmpty(),
    )

    companion object {
        const val MODE_CHAT = "chat"
        const val MODE_TUNE = "tune"
        const val MODE_STUDY = "study"

        /** Fine Tuning from the card text and the rules alone (1.0.54): the web's tools are closed. */
        const val MODE_PRINCIPLES = "principles"

        /** Learn About You (1.0.54): an interview that builds the person's profile in USER.md. */
        const val MODE_PROFILE = "profile"

        /** Refactor guide (1.0.66): the deck's guide rewritten whole, reviewed at the end. */
        const val MODE_REFACTOR = "refactor"

        /** Writing the reader's guide (1.0.67): a book for people, a chapter at a time, reviewed at the end. */
        const val MODE_WRITE = "write"

        /** Build with Ai on Present (1.0.71): a deck profile for a video, slide by slide, checked as it goes. */
        const val MODE_PRESENT = "present"

        /** Restyle on Present (1.0.72): the look of a presentation changed from the person's words, and nothing else. */
        const val MODE_RESTYLE = "restyle"

        /** At the duel table (1.0.80): Ai talks in the duel's log, reading the table only when cued. */
        const val MODE_DUEL = "duel"

        /** In Ai World (1.0.97): a question answered by code Ai writes and runs where the person watches. */
        const val MODE_WORLD = "world"

        /**
         * Shootout (Phase S stage 3): one hand judged as Ai's own judge — a request of its own, handed the examples, the
         * rubric and the model's prediction, never the person's answer (skill `shootout-judge`).
         */
        const val MODE_SHOOTOUT = "shootout"

        /** Shootout's interview (Phase S stage 3): how the person judges a matchup, written as its rubric and reviewed on Finish. */
        const val MODE_RUBRIC = "rubric"

        /**
         * Writing effects as code (Phase D step 2, D.md §3.6): started only by the person's go, it writes the asked cards'
         * `lib/effects/<passcode>.js` in Ai World where the person watches (skill `effects-author`).
         */
        const val MODE_EFFECTS = "effects"

        /**
         * A course study (the person's Study a course): Ai reads a guide someone wrote, chapter by chapter in the study's
         * browser, takes notes and distils them into the deck's guide — unattended, reviewed when the person comes back.
         * Each step is a conversation of its own, offered `CourseTools.forStep`'s tools alone.
         */
        const val MODE_COURSE = "course"

        /**
         * Sleep's Ai part (Phase W, W.3c): one cluster of a deck's entries or one label of its guide a call, offered
         * `sleep_propose` alone — it proposes ops for the person's Keep and writes nothing, checks nothing, asks no advisor.
         */
        const val MODE_SLEEP = "sleep"

        /** The modes that work in Ai World, shown in its Thoughts. */
        val WORLD_MODES = setOf(MODE_WORLD, MODE_EFFECTS)

        /**
         * One seat of an Ai vs Ai match (`docs/phases/C.md` §6): the conversation a seat's session had with the referee,
         * kept for the person to read. Read-only: a message typed into it starts a new conversation.
         */
        const val MODE_MATCH = "ai-vs-ai"

        /**
         * O.5c: the start of an Ai vs Ai or Lounge seat's conversation id — kept on this device alone (`InboundPath.aiPrivate`)
         * and never read by `recall`, so a seat's reasoning about its hidden hand reaches no other device and no other Ai.
         */
        const val SEAT_PREFIX = "seat-"

        private val MATCH_MODE = Regex("\"mode\"\\s*:\\s*\"" + "ai-vs-ai" + "\"")

        /**
         * Whether a stored conversation's [text] is a seat's (O.5c, the review of slice d): its mode, whatever its id — a
         * seat kept before `seat-` ids existed is held back from sync by this, not by its path.
         */
        fun isSeatText(text: String): Boolean = MATCH_MODE.containsMatchIn(text)

        /**
         * Whether Ai may read [s] back — `recall`, `session_search`, any reader of stored conversations (the review of
         * 46658159: `session_search` read every seat's): never a seat's, by its mode or by its id.
         */
        fun readableByAi(s: AiSession): Boolean = s.mode != MODE_MATCH && !s.id.startsWith(SEAT_PREFIX)

        /**
         * One agent of a crew (Phase O, `docs/phases/O.md` §4): a task started by Ai's conversation to work beside it — its
         * role's tools alone, its report its last words.
         */
        const val MODE_AGENT = "agent"

        /**
         * Heavy Swarm (Phase X, `docs/phases/X.md` §6): a unit of a campaign, run as a crew in a conversation of its own —
         * its writes are drafts for the advisor's Keep, never the stores; it changes no deck and opens no other.
         */
        const val MODE_SWARM = "swarm"

        /** Heavy Swarm's advisor (`X.md` §5.4): one draft judged through `swarm_verdict` alone; no deck, no advisor of its own. */
        const val MODE_KEEPER = "keeper"

        /** Heavy Swarm's planner (`X.md` §8): one look-only task a cycle proposing work through `swarm_propose` alone. */
        const val MODE_PLANNER = "planner"

        /** What an old tool result is cut to once the person clears them. */
        const val CLEARED = 200

        /**
         * Learn from a seminar (kai, 2026-12): what the person did and said while teaching the deck, read a part at a time, written
         * into its guide and playbook for the person's Keep, every entry citing its moment (`seminar:<id>@mm:ss`).
         */
        const val MODE_SEMINAR = "seminar"

        /** The modes that are Fine Tuning of a deck, and end on a session report. */
        val DECK_MODES = setOf(MODE_TUNE, MODE_STUDY, MODE_PRINCIPLES, MODE_SEMINAR)
    }
}
