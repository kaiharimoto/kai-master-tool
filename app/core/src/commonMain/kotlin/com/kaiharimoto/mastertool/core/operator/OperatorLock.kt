package com.kaiharimoto.mastertool.core.operator

import com.kaiharimoto.mastertool.core.ai.lab.LabDesk
import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.ToolTier
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import com.kaiharimoto.mastertool.core.ai.web.OneLine
import com.kaiharimoto.mastertool.core.ai.web.Untrusted
import com.kaiharimoto.mastertool.core.input.DeskAction
import kotlinx.serialization.builtins.MapSerializer
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull

/**
 * The target lock (`docs/operator/REDTEAM.md` C1.2, S5): a message of Ai's is information, never a permission, so nothing is
 * done *because Ai asked*. From the moment a message of Ai's is posted until [WINDOW_MS] after Claude first read it, the
 * operator refuses what Ai could have asked for — whatever the message names, since its words can ask about anything and code
 * stamps only where it came from (the review of S5, finding 2):
 * - every exception call ([Reach.TARGETED], [Reach.ALWAYS]: a crew's Start or Keep, a tray answer, taking a task or a crew up
 *   again, kai's own moves);
 * - every change as kai ([Reach.CHANGING], finding 3): Ai's tools of Changes or Deleting through desk_ai_tool, an action that
 *   is not only a look, a settings patch;
 * - an update that installs or a restart ([Reach.UNATTENDED]) — but an unread message holds those at most [UNREAD_MS] from its
 *   posting (finding 6), so a message nobody reads can never keep kai's computer from updating.
 *
 * An unread message holds the rest without end: Claude reads it first. What narrows stays open — stop, hold, undo, a note —
 * and so do reads, and turning the operator off. After the window, a Keep still needs Claude's own read of what it keeps,
 * logged after the latest message of Ai's Claude read ([keepNeedsRead]), so a Keep is never taken on Ai's word. Pure.
 */
object OperatorLock {
    const val WINDOW_MS = 30 * 60_000L

    /** The longest an unread message holds an update or a restart (finding 6). */
    const val UNREAD_MS = 2 * 60 * 60_000L

    /** How a call stands under the lock. */
    enum class Reach {
        /** Not an exception and no change: reads, Ai's reading tools, an update asked about, turning the operator off. */
        OPEN,

        /** Only narrows what runs: stop, hold, undo, a note. */
        NARROWING,

        /** A change as kai (finding 3): held while any message of Ai's holds. */
        CHANGING,

        /** An exception on a crew or a campaign: held while any message of Ai's holds, whichever it names (finding 2). */
        TARGETED,

        /** An exception on everything: held while any message of Ai's holds. */
        ALWAYS,

        /** Kai's unattended update and restart: held while a read message's window runs, and an unread one at most [UNREAD_MS]. */
        UNATTENDED,
    }

    /** What [m] is about, as code stamped it: an Ai message's `about` and its deck — said in a refusal, and a Keep's read. */
    fun targets(m: InboxMessage): Set<String> =
        if (!m.isAi) emptySet() else (m.about + listOfNotNull(m.deck.takeIf { it.isNotEmpty() }?.let { "deck:$it" })).toSet()

    /** How long a light message ([light]) holds the exceptions after it is read (the second review's L5, its decision). */
    const val LIGHT_MS = 5 * 60_000L

    /**
     * A light message (the second review, L5): Ai's answer to a turn Claude itself took ([OperatorInbox.AI_REPLY] with its
     * `replyTo`), from a conversation whose root read nothing from outside. It holds only the exceptions — a Keep, a tray
     * answer, a resume or open, a crew's Start, kai's own moves — and only until [LIGHT_MS] after it is read; changes as kai
     * and an update or a restart only while it is unread. Anything Ai sent of its own accord, or any message from a tainted
     * root, holds everything for the full window.
     */
    fun light(m: InboxMessage): Boolean = m.kind == OperatorInbox.AI_REPLY && m.replyTo > 0 && m.taint.isEmpty() && m.opened

    /**
     * Whether a turn's hold ([OperatorInbox.AI_TURN], the review of G2, D) is let go: its answer ([OperatorInbox.AI_REPLY]
     * answering the turn, from its conversation) was read, or — with no answer: the session changed, the governor refused it,
     * the run failed or the app closed — the code's end of it ([OperatorInbox.AI_TURN_END], about the turn's key, kept in Ai's
     * store where this lock looks) was read. Unread, it holds.
     */
    fun released(turn: InboxMessage, messages: List<InboxMessage>, delivered: Map<String, Long>): Boolean {
        val key = OperatorInbox.turnKey(turn.source, turn.replyTo)
        return messages.any { r ->
            r.id > turn.id && delivered[OperatorDeliveries.key(r)] != null && (
                (r.kind == OperatorInbox.AI_REPLY && r.replyTo == turn.replyTo && r.source == turn.source) ||
                    ((r.kind == OperatorInbox.AI_TURN_END || !r.isAi) && key in r.about)
                )
        }
    }

    /** Whether a turn's hold, not yet let go, holds a call of [reach]: every one that acts, an update or a restart for [UNREAD_MS]. */
    private fun turnHolds(m: InboxMessage, now: Long, reach: Reach): Boolean = when (reach) {
        Reach.OPEN, Reach.NARROWING -> false
        Reach.UNATTENDED -> now - m.at < UNREAD_MS
        else -> true
    }

    /**
     * Whether [m] holds a call of [reach] at [now]: from its posting until [WINDOW_MS] after it was first read ([deliveredAt]);
     * unread, without end — but an update or a restart at most [UNREAD_MS] from its posting. A [light] message holds less.
     */
    fun holds(m: InboxMessage, deliveredAt: Long?, now: Long, reach: Reach = Reach.ALWAYS): Boolean {
        if (!m.isAi || reach == Reach.OPEN || reach == Reach.NARROWING) return false
        // A turn's hold is let go by what answers it, never by its own read ([released], judged where all are seen).
        if (m.kind == OperatorInbox.AI_TURN) return turnHolds(m, now, reach)
        // A turn's end holds nothing itself: its read lets its turn go.
        if (m.kind == OperatorInbox.AI_TURN_END) return false
        if (light(m)) return when (reach) {
            Reach.TARGETED, Reach.ALWAYS -> deliveredAt == null || now - deliveredAt < LIGHT_MS
            Reach.UNATTENDED -> deliveredAt == null && now - m.at < UNREAD_MS
            else -> deliveredAt == null
        }
        return when {
            deliveredAt != null -> now - deliveredAt < WINDOW_MS
            reach == Reach.UNATTENDED -> now - m.at < UNREAD_MS
            else -> true
        }
    }

    /**
     * How [tool] (and its [op]) stands: [personOnly] for an action that is kai's alone, [confirm] for an update that installs,
     * [changes] for a desk_ai_tool, desk_action or desk_set_prefs call that changes something ([aiToolChanges],
     * [actionChanges], [prefsChange]).
     */
    fun reach(tool: String, op: String? = null, personOnly: Boolean = false, confirm: Boolean = false, changes: Boolean = false): Reach = when (tool) {
        OperatorTools.UPDATE -> if (confirm) Reach.UNATTENDED else Reach.OPEN
        OperatorTools.RESTART -> Reach.UNATTENDED
        OperatorTools.ACTION -> if (personOnly) Reach.ALWAYS else if (changes) Reach.CHANGING else Reach.OPEN
        OperatorTools.AI_TOOL, OperatorTools.SET_PREFS -> if (changes) Reach.CHANGING else Reach.OPEN
        OperatorTools.NOTE -> Reach.NARROWING
        // The harness lab: its reads are open, a stop narrows, and making, starting, judging or deciding is a change (a start spends).
        OperatorTools.LAB -> when {
            op == LabDesk.STOP -> Reach.NARROWING
            LabDesk.reads(op) -> Reach.OPEN
            else -> Reach.CHANGING
        }
        OperatorTools.CREW -> when (op) {
            "start" -> Reach.ALWAYS
            "keep", "answer", "resume", "open" -> Reach.TARGETED
            else -> Reach.NARROWING
        }
        else -> Reach.OPEN
    }

    /**
     * Whether Ai's [tool] called with [input] is held as a change (the second review, M1): everything but a plain read — one of
     * the look-only tools ([AiTools.readOnly]), not one that talks with the person or keeps state ([ToolTiers.CONVERSATION]:
     * `predict`, `todo_write`…), whose tiers are Reading alone. So the web, the community's lists, a video, a change or a
     * delete are held, and a tool this build does not know is.
     */
    fun aiToolChanges(tool: String, input: JsonObject): Boolean {
        val spec = AiTools.named(tool) ?: return true
        if (tool !in AiTools.readOnly || tool in ToolTiers.CONVERSATION) return true
        return ToolTiers.tiersOf(spec, input) != setOf(ToolTier.READ)
    }

    /**
     * How an operate call stands, from its tool and its arguments alone: what the lock judges and what the operator's log keeps
     * (`OperatorCall.reach`), worked out once for both.
     */
    fun reachOf(tool: String, input: JsonObject): Reach {
        val op = ToolArgs.string(input, "op")?.trim()
        val action = if (tool == OperatorTools.ACTION) ToolArgs.string(input, "action")?.trim()?.uppercase()?.let { a -> DeskAction.entries.firstOrNull { it.name == a } } else null
        val changes = when (tool) {
            OperatorTools.ACTION -> actionChanges(action)
            OperatorTools.AI_TOOL -> ToolArgs.string(input, "page_of") == null &&
                aiToolChanges(ToolArgs.string(input, "tool")?.trim().orEmpty(), (input["input"] as? JsonObject) ?: JsonObject(emptyMap()))
            OperatorTools.SET_PREFS -> prefsChange(input["patch"] as? JsonObject)
            else -> false
        }
        return reach(
            tool, op,
            personOnly = action != null && action in DeskAction.PERSON_ONLY,
            confirm = tool == OperatorTools.UPDATE && ToolArgs.bool(input, "confirm") == true,
            changes = changes,
        )
    }

    /** Whether a call of [reach] is one the lock can hold: what `because` is written on (the second review, L10). */
    fun acts(reach: Reach): Boolean = reach != Reach.OPEN && reach != Reach.NARROWING

    /**
     * The actions that only look or move the view: a page, a panel shown or hidden, the zoom, the selection, the focus, a
     * replay stepped through. Every other action — a deck's or a presentation's edit, an import, a run, a step through a web
     * that saves — is a change (fails closed: an action added later is a change until it is listed here). Held to it by a test
     * that runs each one and finds nothing stored changed (the second review, L8): Show list (it makes a list when none is),
     * the Groups key (it drops a group being drawn), the World's window steps (its desk is kept) and the Mapper's steps are not.
     */
    val LOOKS: Set<DeskAction> = setOf(
        DeskAction.PALETTE, DeskAction.HELP, DeskAction.DISMISS,
        DeskAction.GO_DECKS, DeskAction.GO_BUILDER, DeskAction.GO_SIDING, DeskAction.GO_FORMAT, DeskAction.GO_PREP,
        DeskAction.GO_SETTINGS, DeskAction.GO_PRESENT, DeskAction.GO_DUEL, DeskAction.GO_WORLD, DeskAction.GO_SHOOTOUT,
        DeskAction.GO_MAPPER,
        DeskAction.FOCUS_SEARCH, DeskAction.POOL_PREVIOUS, DeskAction.POOL_NEXT, DeskAction.VIEW_SELECTED,
        DeskAction.TOGGLE_INSPECTOR, DeskAction.TOGGLE_POOL, DeskAction.TOGGLE_FILTERS, DeskAction.ISSUES,
        DeskAction.ZOOM_IN, DeskAction.ZOOM_OUT, DeskAction.ZOOM_RESET, DeskAction.ZEN, DeskAction.IMMERSIVE,
        DeskAction.SELECT_LEFT, DeskAction.SELECT_RIGHT, DeskAction.ADVANCED_SEARCH, DeskAction.AI_PANEL,
        DeskAction.PRESENT_ZOOM_IN, DeskAction.PRESENT_ZOOM_OUT, DeskAction.PRESENT_ZOOM_FIT,
        DeskAction.DUEL_FOCUS_UP, DeskAction.DUEL_FOCUS_DOWN, DeskAction.DUEL_FOCUS_LEFT, DeskAction.DUEL_FOCUS_RIGHT,
        DeskAction.DUEL_FOCUS_ROW_START, DeskAction.DUEL_FOCUS_ROW_END, DeskAction.DUEL_COORDINATES,
        DeskAction.REPLAY_BACK, DeskAction.REPLAY_FORWARD, DeskAction.REPLAY_BACK_PHASE, DeskAction.REPLAY_FORWARD_PHASE,
        DeskAction.REPLAY_BACK_TURN, DeskAction.REPLAY_FORWARD_TURN, DeskAction.REPLAY_START, DeskAction.REPLAY_END,
        DeskAction.SHOOTOUT_RESULTS, DeskAction.MAPPER_LIBRARY, DeskAction.MAPPER_STARTERS,
    )

    /** Whether [action] changes something: anything not in [LOOKS], and any name this build does not know. */
    fun actionChanges(action: DeskAction?): Boolean = action == null || action !in LOOKS

    /** Whether a settings [patch] changes something: anything but turning the operator off, alone (`{"operator":{"on":false}}`). */
    fun prefsChange(patch: JsonObject?): Boolean {
        if (patch == null || patch.keys != setOf("operator")) return true
        val o = patch["operator"] as? JsonObject ?: return true
        return o.keys != setOf("on") || (o["on"] as? JsonPrimitive)?.booleanOrNull != false
    }

    /** A refusal: its code and its words, said to Claude and kept in the log. */
    data class Refusal(val code: String, val words: String) {
        val said: String get() = OperatorCodes.say(code, words)
    }

    /**
     * Why a call of [reach] is refused at [now], or null: the first message of Ai's that holds it, whatever it is about
     * (finding 2). [delivered] is each message's first read ([OperatorDeliveries.key]).
     */
    fun refusal(reach: Reach, messages: List<InboxMessage>, delivered: Map<String, Long>, now: Long): Refusal? {
        if (reach == Reach.OPEN || reach == Reach.NARROWING) return null
        val hit = messages.firstOrNull {
            if (it.kind == OperatorInbox.AI_TURN) !released(it, messages, delivered) && turnHolds(it, now, reach)
            else holds(it, delivered[OperatorDeliveries.key(it)], now, reach)
        } ?: return null
        if (hit.kind == OperatorInbox.AI_TURN) {
            return Refusal(
                OperatorCodes.LOCK,
                "This waits: your turn in conversation ${hit.source} is with Ai (its hold, #${hit.id}). Its answer — or the app's " +
                    "notice that none came — comes to your inbox: read it (desk_wait, desk_inbox), and this opens as that answer " +
                    "allows. Reads, stop, hold, undo, notes and turning this server off stay open.",
            )
        }
        val about = targets(hit).joinToString().ifEmpty { "its conversation" }
        val read = delivered[OperatorDeliveries.key(hit)]
        val what = when (reach) {
            Reach.CHANGING -> "Changes as kai wait"
            Reach.UNATTENDED -> "An update or a restart waits"
            else -> "This waits"
        }
        val tail = "What Ai asks is never done because Ai asked. Reads, stop, hold, undo, notes and turning this server off stay open."
        val words = when {
            read != null -> "$what: Ai's message #${hit.id} (from ${hit.source}, about $about) was read ${(now - read) / 60_000} " +
                "minutes ago, and this opens ${(read + (if (light(hit)) LIGHT_MS else WINDOW_MS) - now + 59_999) / 60_000} minutes from now. $tail"
            reach == Reach.UNATTENDED -> "$what: Ai's message #${hit.id} (from ${hit.source}, about $about) has not been read. Read " +
                "it first (desk_inbox with after: ${hit.id - 1}); unread, it holds an update or a restart for at most ${UNREAD_MS / 60_000} minutes from " +
                "its posting, ${(hit.at + UNREAD_MS - now + 59_999) / 60_000} minutes from now. $tail"
            else -> "$what: Ai's message #${hit.id} (from ${hit.source}, about $about) has not been read. Read it first " +
                "(desk_inbox with after: ${hit.id - 1}): unread, it holds this without end; " + when {
                    light(hit) && reach == Reach.CHANGING -> "once read, it opens (an answer to your own turn). "
                    light(hit) -> "once read, for ${LIGHT_MS / 60_000} minutes after (an answer to your own turn). "
                    else -> "once read, for ${WINDOW_MS / 60_000} minutes after. "
                } + tail
        }
        return Refusal(OperatorCodes.LOCK, words)
    }

    /**
     * The most of messages' words one refusal hands over ([handOver]): with the code's own words before them, a page of the
     * operator's result stays under its 15,000 characters.
     */
    const val HANDOVER_CHARS = 10_000

    /** The messages of [messages] (Ai's store) not yet read by any reader, oldest first: what a refusal hands over. */
    fun unread(messages: List<InboxMessage>, delivered: Map<String, Long>): List<InboxMessage> =
        messages.filter { it.isAi && delivered[OperatorDeliveries.key(it)] == null }.sortedBy { it.id }

    /**
     * Which of [unread] one refusal hands over (IMPROVEMENTS 68): oldest first, as many as fit in [cap] characters of their
     * words as Claude reads them ([OperatorInbox.words]), and always the first — a message's words are bounded where it is
     * kept, so none is too long to give.
     */
    fun handOver(unread: List<InboxMessage>, cap: Int = HANDOVER_CHARS): List<InboxMessage> {
        val out = ArrayList<InboxMessage>()
        var size = 0
        for (m in unread) {
            val n = OperatorInbox.words(m).length
            if (out.isNotEmpty() && size + n > cap) break
            out += m
            size += n
        }
        return out
    }

    /**
     * The refusal of a call that handed [given] over to Claude (IMPROVEMENTS 68). A client whose tool list was fetched from
     * an older build has no desk_inbox, and an unread message held it without end. So a refused call carries the messages
     * not yet read, each in its envelope as desk_inbox says it ([OperatorInbox.words]: Ai's words in [Untrusted.wrap]), and
     * its caller records them read, by id and time, as desk_inbox does — the window runs from that read. The call itself is
     * never made: it was asked before they were read. [after] is how the call stands now that they are read (null: nothing
     * holds it), [left] how many unread are still to come. The code's own words come first and run past the 200 characters
     * the operator's log keeps of a refusal, so no word of Ai's is copied there.
     */
    fun handedOver(after: Refusal?, given: List<InboxMessage>, left: Int): Refusal {
        val ids = given.joinToString(", ") { "#${it.id}" }
        val words = buildString {
            append("This call was not made: it was asked before you had read ")
            append(if (given.size == 1) "Ai's message $ids, which" else "Ai's messages $ids, which")
            append(" this refusal now hands you below — kept as your read, as desk_inbox keeps one, so your tool list need not ")
            append("have desk_inbox. ")
            append(after?.words?.let { "Now: $it" } ?: "Now that you have read it, nothing holds a call like this: make it again if you still mean to.")
            if (left > 0) append(" $left more of Ai's messages are unread: the next call held by them hands them over, or desk_inbox.")
            append("\n\n")
            given.forEach { append(OperatorInbox.words(it)).append("\n\n") }
        }.trimEnd()
        return Refusal(OperatorCodes.LOCK, words)
    }

    /**
     * After the window, a Keep on [targets]: the latest message of Ai's Claude read — whatever it was about, since its words
     * can name anything (finding 2) — needs a read of Claude's own of [targets] ([OperatorCall.reads]) in [calls] made after
     * it, or the Keep is refused. Null when Claude read none, or the read is there.
     */
    fun keepNeedsRead(targets: Set<String>, messages: List<InboxMessage>, delivered: Map<String, Long>, calls: List<OperatorCall>): Refusal? {
        val latest = messages.filter(OperatorInbox::fromAi)
            .mapNotNull { m -> delivered[OperatorDeliveries.key(m)]?.let { m to it } }
            .maxByOrNull { it.second } ?: return null
        val (m, read) = latest
        if (calls.any { c -> c.ok && c.at > read && c.reads.any { it in targets } }) return null
        val what = targets.joinToString().ifEmpty { "it" }
        return Refusal(
            OperatorCodes.LOCK,
            "You read Ai's message #${m.id} before this Keep: Keep $what after reading it yourself, after the message " +
                "(desk_runs with its id, or desk_read of its log). A Keep is never taken on Ai's word for what a write holds.",
        )
    }

    /**
     * What a read of Claude's covers (for [keepNeedsRead]), by code: desk_runs with an id reads that crew, campaign or study;
     * desk_read of a crew's or a campaign's file reads it. A path that climbs (`..`) or starts at a root covers nothing.
     */
    fun readTargets(tool: String, id: String?, path: String?): List<String> = when (tool) {
        OperatorTools.RUNS -> id?.trim()?.takeIf { it.isNotEmpty() && OneLine.of(it) == it && '/' !in it && '\\' !in it }
            ?.let { listOf("crew:$it", "campaign:$it", "study:$it") }.orEmpty()
        OperatorTools.READ -> {
            val raw = path.orEmpty().trim().replace('\\', '/')
            val rooted = raw.startsWith("/") || (raw.length >= 2 && raw[1] == ':') || raw.startsWith("~")
            val segments = raw.split('/')
            if (rooted || segments.any { it == ".." }) emptyList() else {
                val parts = segments.filter { it.isNotEmpty() && it != "." }
                when {
                    parts.size >= 3 && parts[0] == "ai" && parts[1] == "crews" -> listOf("crew:${parts[2]}")
                    parts.size >= 3 && parts[0] == "ai" && parts[1] == "swarm" -> listOf("campaign:${parts[2]}")
                    else -> emptyList()
                }
            }
        }
        else -> emptyList()
    }
}

/**
 * When each message of Ai's was first read by any reader (S5): what the lock's window runs from. Keyed by the message's id
 * and time ([key]), so an inbox begun again — ids from 1 — can never find an old message's read and open a window early. Kept
 * in `operator/delivered.json`, written whole and moved into place, and pruned only with its messages ([retain]). A file that
 * cannot be read is [decode]d as null, and its caller reads every message as unread (the second review, L12): held until
 * read again — `after:` in the refusal shows it — and an update or a restart at most two hours. Pure; its caller holds a lock.
 */
class OperatorDeliveries(initial: Map<String, Long> = emptyMap()) {
    private val first = HashMap(initial)

    val all: Map<String, Long> get() = first.toMap()

    /** [messages] read at [now]: each one's first read kept; true when any was new (the file is written again). */
    fun read(messages: List<InboxMessage>, now: Long): Boolean {
        var changed = false
        messages.forEach { m -> key(m).let { k -> if (k !in first) { first[k] = now; changed = true } } }
        return changed
    }

    /**
     * Only the reads of [kept] messages stay (the second review, M4): a record goes with its message, never before it — a
     * message whose read was let go would hold again as unread while the reader's cursor is past it. True when any went.
     */
    fun retain(kept: List<InboxMessage>): Boolean {
        val keys = kept.mapTo(HashSet()) { key(it) }
        // The keys first, then the removals: an entry read after its map changed is refused on some platforms (wasm).
        val gone = first.keys.filter { it !in keys }
        gone.forEach { first.remove(it) }
        return gone.isNotEmpty()
    }

    companion object {
        const val FILE = "delivered.json"
        private val json = Json { ignoreUnknownKeys = true }
        private val map = MapSerializer(String.serializer(), Long.serializer())

        /** A message's key: its id and its time, "id@at". */
        fun key(m: InboxMessage): String = "${m.id}@${m.at}"

        /**
         * The file's reads, or null when it is there and cannot be read. A key of an id alone (written before this build) is
         * matched to the kept message of that id posted before the read, else dropped; nothing is read from a missing file.
         */
        fun decode(text: String?, messages: List<InboxMessage> = emptyList()): Map<String, Long>? {
            if (text == null) return emptyMap()
            val raw = runCatching { json.decodeFromString(map, text) }.getOrNull() ?: return null
            return raw.mapNotNull { (k, v) ->
                if ('@' in k) k to v else k.toLongOrNull()?.let { id -> messages.firstOrNull { it.id == id && it.at <= v }?.let { key(it) to v } }
            }.toMap()
        }

        fun encode(d: Map<String, Long>): String = json.encodeToString(map, d)


    }
}

/**
 * The messages read since Claude's last operate call (REDTEAM E5, S5): written by code into that call's line
 * ([OperatorCall.because]), so "what Claude did after Ai's message" is a query, never a judgment. One list for the desk: the
 * operate tools carry no reader, and a second Claude is one loop too many (A11). In memory; the log line is what is kept.
 */
class OperatorBecause {
    private val since = LinkedHashSet<Long>()

    fun read(ids: List<Long>) {
        since.addAll(ids)
        while (since.size > MAX) since.remove(since.first())
    }

    /** The ids read since the last operate call, taken. */
    fun take(): List<Long> = since.toList().also { since.clear() }

    companion object {
        const val MAX = 100
    }
}
