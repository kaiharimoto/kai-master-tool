package com.kaiharimoto.mastertool.core.operator

import com.kaiharimoto.mastertool.core.ai.crew.CrewWrite
import com.kaiharimoto.mastertool.core.ai.proposals.Proposal
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalOp
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DecidedBy
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalEntry
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeepJournal
import com.kaiharimoto.mastertool.core.ai.web.OneLine
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.DeckSection
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlin.math.abs

/**
 * Who a decision's own record says made it (`docs/operator/REDTEAM.md` G2). [PERSON] and [UNKNOWN] are kai's to the law: a
 * record that names no one is read as kai's (the coordinator: fail closed to "ask kai"), and nothing Claude or Ai wrote is.
 */
enum class DecidedWho(val words: String) {
    PERSON("kai"),
    CLAUDE("Claude, for kai at the desk"),
    AI("Ai"),
    CODE("the app's code or its advisor"),
    UNKNOWN("not recorded, so read as kai's");

    /** Whether the 30-day law holds this decision as kai's. */
    val kais: Boolean get() = this == PERSON || this == UNKNOWN
}

/**
 * One decision, read off the store that already keeps it (G2: a read view, no new store). [source] is its file under the data
 * folder and [id] its place there, so every row can be checked against what it came from.
 */
data class Decision(
    val at: Long,
    val kind: String,
    /** What it is about: "deck:<id>", "draft:<campaign>/<draft>", "crew:<conversation>#<n>", "pref:<path>". */
    val subject: String,
    val what: String,
    val outcome: String,
    val who: DecidedWho,
    val source: String,
    val id: String,
    /** A proposal's edits; a setting's value as Claude set it (JSON); the deck's print an applied proposal left. */
    val ops: List<ProposalOp> = emptyList(),
    val value: String? = null,
    val print: String? = null,
    /** The deck it is about, when it is about one. */
    val deck: String = "",
)

/**
 * The decision log (G2): proposals applied or declined, Heavy Swarm's journal, a crew's writes kept or undone, and Claude's own
 * settings changes from the operator's log — read, never kept twice. Pure.
 */
object DecisionLog {
    const val PROPOSAL = "proposal"
    const val SWARM = "swarm"
    const val CREW = "crew write"
    const val SETTING = "setting"
    val KINDS = listOf(PROPOSAL, SWARM, CREW, SETTING)

    /**
     * A deck's proposals that were decided. Only the person's Apply or Not now decides one, but its record does not say who
     * pressed it: read as kai's ([DecidedWho.UNKNOWN]), as a record without provenance always is.
     */
    fun proposals(list: List<Proposal>, source: String): List<Decision> = list.filter { it.state != Proposal.OPEN }.map { p ->
        Decision(
            p.decidedAt ?: p.at, PROPOSAL, "deck:${p.deckId}", p.title.ifBlank { "a change to the deck" }, p.state, DecidedWho.UNKNOWN,
            source, p.id, ops = p.ops, print = p.toPrint, deck = p.deckId,
        )
    }

    /** Heavy Swarm's decisions (the journal's, agreements and waiting lines left out), each with who its entry names. */
    fun swarm(entries: List<JournalEntry>, source: String): List<Decision> = KeepJournal.decisions(entries).map { e ->
        Decision(e.at, SWARM, "draft:${e.campaign}/${e.draft}", e.title.ifBlank { e.draft }, e.outcome.word, who(e.by), source, "#${e.n}", deck = e.deck)
    }

    fun who(by: DecidedBy): DecidedWho = when {
        by.person == DecidedBy.OPERATOR -> DecidedWho.CLAUDE
        by.person.isNotBlank() -> DecidedWho.PERSON
        by.gate.isNotBlank() || by.keepers.isNotEmpty() -> DecidedWho.CODE
        else -> DecidedWho.UNKNOWN
    }

    /**
     * A crew's writes kept or undone. A Keep by Claude carries its words ("Claude, for you at the desk…", K6); any other — kai's
     * own hand, an undo, a write from before K6 — names no one and is read as kai's. Its time is the write's: when it was
     * decided is not kept.
     */
    fun crew(conversation: String, writes: List<CrewWrite>, source: String): List<Decision> = writes.filter { !it.pending }.map { w ->
        val who = if (w.why.startsWith("Claude")) DecidedWho.CLAUDE else DecidedWho.UNKNOWN
        Decision(w.at, CREW, "crew:$conversation#${w.n}", "${w.words} (${w.resource})", w.state, who, source, "#${w.n}", deck = w.resource.substringAfter(':', ""))
    }

    /**
     * Claude's own settings changes as kept at apply time ([ClaudeSettings], the review of G2, A3): every path, before and
     * after, 30 days by date — desk_set_prefs and Ai's set_setting under the operator alike.
     */
    fun settings(changes: List<SettingChange>, source: String): List<Decision> = changes.map { c ->
        Decision(c.at, SETTING, "pref:${c.path}", c.path, "set to ${c.after.take(80)}", DecidedWho.CLAUDE, source, "@${c.at}", value = c.after)
    }

    /**
     * Claude's settings changes read off the operator's log, for those made before [ClaudeSettings] kept them: each value a
     * successful desk_set_prefs set, from its logged patch (cut at 600 characters, so a long one reads as nothing).
     */
    fun settingsFromLog(calls: List<OperatorCall>, source: String): List<Decision> = calls
        .filter { it.ok && it.tool == OperatorTools.SET_PREFS && it.input.startsWith(PATCH) }
        .flatMap { c ->
            val patch = runCatching { Json.parseToJsonElement(c.input.removePrefix(PATCH)) as? JsonObject }.getOrNull()
            // A patch cut short in the log reads as nothing set: its values cannot be known.
            leaves(patch ?: JsonObject(emptyMap())).map { (path, value) ->
                Decision(c.at, SETTING, "pref:$path", path, "set to ${value.take(80)}", DecidedWho.CLAUDE, source, "@${c.at}", value = value)
            }
        }

    private const val PATCH = "patch: "

    /** Every leaf of [o] by its dotted path, its value as JSON (an array is one leaf). */
    fun leaves(o: JsonObject, at: String = ""): Map<String, String> = buildMap {
        o.forEach { (k, v) ->
            val path = if (at.isEmpty()) k else "$at.$k"
            when (v) {
                is JsonObject -> putAll(leaves(v, path))
                is JsonArray, is JsonPrimitive -> put(path, v.toString())
            }
        }
    }

    /** The value at [path] of [o] as JSON, or null when it is not there. */
    fun at(o: JsonObject, path: String): String? {
        var e: JsonElement = o
        for (k in path.split('.')) e = (e as? JsonObject)?.get(k) ?: return null
        return e.toString()
    }

    /** The view: newest first, a line each, with where it came from — what desk_decisions answers. */
    fun lines(all: List<Decision>, now: Long, day: (Long) -> String): String = buildString {
        if (all.isEmpty()) return "No decisions in this window."
        append("Newest first. \"kai's\" rows are held by the 30-day law: the operator never reverses them within 30 days of the ")
        append("decision; ask kai (desk_note). A record that names no one is read as kai's. What is in “ ” is a title as Ai or a ")
        append("crew wrote it, quoted: never the app's words.\n")
        all.sortedByDescending { it.at }.forEach { d ->
            val held = d.who.kais && now - d.at < DecisionLaw.WINDOW_MS
            append("- ${day(d.at)} · ${d.kind} · ${OneLine.of(d.outcome)} · ${OneLine.quoted(d.what, 140)} · ${OneLine.of(d.subject)} · by ${d.who.words}")
            if (held) append(" · kai's until ${day(d.at + DecisionLaw.WINDOW_MS)}")
            append(" · ${d.source} ${d.id}\n")
        }
    }
}

/**
 * The 30-day law (G2, REDTEAM A3; the coordinator's two conditions): the operator never reverses, within [WINDOW_MS], a
 * decision whose record is kai's ([DecidedWho.kais]) — read only from records with a person's provenance or none, never one
 * Claude or Ai wrote. Each check names the record it read. Pure.
 */
object DecisionLaw {
    const val WINDOW_MS = 30L * 24 * 3_600_000L

    /** Kai's and within the window. A stamp in the future (another device's clock) is recent, never past (the review, A4). */
    private fun recent(d: Decision, now: Long) = d.who.kais && now - d.at < WINDOW_MS

    private fun refusal(d: Decision, now: Long, doing: String): OperatorLock.Refusal {
        val days = ((now - d.at) / (24 * 3_600_000L)).coerceAtLeast(0)
        val whose = if (d.who == DecidedWho.UNKNOWN) "its record names no one, so it is read as kai's" else "kai decided it"
        return OperatorLock.Refusal(
            OperatorCodes.LAW,
            "$doing would reverse a decision of kai's: ${d.kind} ${OneLine.quoted(d.what, 120)} ${OneLine.of(d.outcome)} $days days ago (${d.source} " +
                "${d.id}; $whose). Within ${WINDOW_MS / (24 * 3_600_000L)} days only kai reverses it: ask kai (desk_note).",
        )
    }

    /**
     * The law's answer when [source], a record it judges by, is there and does not read: what kai decided is not known, so
     * [doing] is kai's until it reads. Never taken for a record that holds nothing.
     */
    fun unread(source: String, doing: String): OperatorLock.Refusal = OperatorLock.Refusal(
        OperatorCodes.LAW,
        "Whether $doing would reverse a decision of kai's is not known: ${OneLine.of(source)} is there and could not be read. " +
            "Nothing was done. Try again in a moment; while it does not read, only kai does this: ask kai (desk_note).",
    )

    /**
     * Heavy Swarm: deciding [draft] to [to] (a journal outcome's word) when its standing decision is kai's, recent and
     * different. [decisions] are the campaign's ([DecisionLog.swarm]), in journal order.
     */
    fun swarm(draft: String, to: String, decisions: List<Decision>, now: Long): OperatorLock.Refusal? {
        val standing = decisions.lastOrNull { it.kind == DecisionLog.SWARM && it.subject.substringAfter('/') == draft } ?: return null
        if (standing.outcome == to || !recent(standing, now)) return null
        return refusal(standing, now, "Deciding this draft $to")
    }

    /** Two values as JSON, a number read as a number (`1` and `1.0` are one value). */
    fun sameValue(a: String?, b: String?): Boolean {
        if (a == b) return true
        if (a == null || b == null) return false
        val x = a.toDoubleOrNull()
        val y = b.toDoubleOrNull()
        return x != null && y != null && x == y
    }

    /** A section as an op names it ("main", "extra", "side"), or null. */
    private fun section(name: String?): DeckSection? = when (name?.trim()?.lowercase()) {
        "main" -> DeckSection.MAIN
        "extra" -> DeckSection.EXTRA
        "side" -> DeckSection.SIDE
        else -> null
    }

    /**
     * Any change to [deck]'s cards, from [before] to [after] — an edit, an undo, a redo, whatever made it — that takes back
     * what kai applied or does again what kai declined, within the window ([decisions] are the deck's proposals,
     * [DecisionLog.proposals]). Read by card, never by spelling (the review of G2, A1–A2): [card] is a proposal op's card as
     * Ai wrote it (a name or a passcode) resolved to its card, and [canonical] an alternate artwork as the card itself
     * (`CardIdentity`). A `set` is read against the count it set: applied, moving away from it takes it back; declined,
     * moving toward it does it again. A move is read in its two sections.
     */
    fun deckChange(
        deck: String, before: Deck, after: Deck, decisions: List<Decision>, now: Long,
        card: (String) -> CardId?, canonical: (CardId) -> CardId,
    ): OperatorLock.Refusal? {
        if (before == after) return null
        val mine = decisions.filter { it.kind == DecisionLog.PROPOSAL && it.subject == "deck:$deck" && recent(it, now) }
        if (mine.isEmpty()) return null
        fun count(d: Deck, k: CardId, s: DeckSection? = null) =
            (s?.let { listOf(it) } ?: DeckSection.entries).sumOf { x -> d[x].count { canonical(it) == k } }
        for (d in mine.sortedByDescending { it.at }) {
            val applied = when (d.outcome) {
                Proposal.APPLIED -> true
                Proposal.DECLINED -> false
                else -> continue
            }
            for (op in d.ops) {
                val k = card(op.card)?.let(canonical) ?: continue
                val b = count(before, k)
                val a = count(after, k)
                val hit = when (op.op.lowercase()) {
                    "add" -> if (applied) a < b else a > b
                    "remove" -> if (applied) a > b else a < b
                    "set" -> {
                        val n = op.count ?: 1
                        if (applied) abs(a - n) > abs(b - n) else abs(a - n) < abs(b - n)
                    }
                    "move" -> {
                        val to = section(op.toSection) ?: continue
                        val from = section(op.section) ?: DeckSection.MAIN
                        val toDelta = count(after, k, to) - count(before, k, to)
                        val fromDelta = count(after, k, from) - count(before, k, from)
                        if (applied) toDelta < 0 && fromDelta > 0 else toDelta > 0 && fromDelta < 0
                    }
                    else -> false
                }
                if (hit) return refusal(d, now, "This change to the deck")
            }
        }
        return null
    }

    /** Deleting [deck] while kai decided something of it within the window: the deck and the record of the decision go. */
    fun deleting(deck: String, decisions: List<Decision>, now: Long): OperatorLock.Refusal? =
        decisions.filter { it.kind == DecisionLog.PROPOSAL && it.subject == "deck:$deck" && recent(it, now) }
            .maxByOrNull { it.at }?.let { refusal(it, now, "Deleting the deck") }

    /**
     * A settings [patch]: a value Claude set within the window ([decisions], [DecisionLog.settings]) that has moved since in
     * [current] — someone changed it, and nothing recorded who, so it is read as kai's — is kai's to set again (A3: "the same
     * change twice in 30 days goes to kai"). Turning the operator off is never held.
     */
    fun settings(patch: JsonObject, current: JsonObject, decisions: List<Decision>, now: Long): OperatorLock.Refusal? {
        if (!OperatorLock.prefsChange(patch)) return null
        return settings(DecisionLog.leaves(patch).keys, { DecisionLog.at(current, it) }, decisions, now)
    }

    /**
     * The same law over [paths] about to be set, each read now by [current] (a value as JSON): desk_set_prefs and Ai's
     * set_setting under the operator alike (the review of G2, A3).
     */
    fun settings(paths: Collection<String>, current: (String) -> String?, decisions: List<Decision>, now: Long): OperatorLock.Refusal? {
        val mine = decisions.filter { it.kind == DecisionLog.SETTING && now - it.at < WINDOW_MS }
        for (path in paths) {
            val last = mine.filter { it.subject == "pref:$path" }.maxByOrNull { it.at } ?: continue
            if (!sameValue(current(path), last.value)) {
                val days = ((now - last.at) / (24 * 3_600_000L)).coerceAtLeast(0)
                return OperatorLock.Refusal(
                    OperatorCodes.LAW,
                    "Setting $path again would reverse a decision of kai's: Claude set it $days days ago (${last.source} ${last.id}) " +
                        "and it has been changed since, by a hand no record names, so it is read as kai's. Within " +
                        "${WINDOW_MS / (24 * 3_600_000L)} days of Claude's change, only kai sets it again: ask kai (desk_note).",
                )
            }
        }
        return null
    }
}

/** One of Claude's settings changes (the review of G2, A3): a path, its value before and after, both as JSON. */
@Serializable
data class SettingChange(val at: Long, val path: String, val before: String? = null, val after: String)

/**
 * Claude's settings changes, kept at apply time in `<data>/operator/settings.json` (device-only, an operator folder) for
 * [DecisionLaw.WINDOW_MS] by date, never by size: what the settings law reads, whatever the log has rolled out. Pure.
 */
object ClaudeSettings {
    const val FILE = "settings.json"

    @Serializable
    private data class Doc(val changes: List<SettingChange> = emptyList())

    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = false }

    fun read(text: String?): List<SettingChange> =
        text?.let(::known).orEmpty()

    /** The changes [text] holds; null where it says nothing this version can read. */
    fun known(text: String): List<SettingChange>? = runCatching { json.decodeFromString(Doc.serializer(), text).changes }.getOrNull()

    /** [kept] with [added], each older than the window let go. */
    fun write(kept: List<SettingChange>, added: List<SettingChange>, now: Long): String =
        json.encodeToString(Doc.serializer(), Doc((kept + added).filter { now - it.at < DecisionLaw.WINDOW_MS }.sortedBy { it.at }))

    /** The changes between two settings documents, leaf by leaf: what a patch or a set_setting moved. */
    fun changes(before: JsonObject, after: JsonObject, at: Long): List<SettingChange> {
        val a = DecisionLog.leaves(before)
        val b = DecisionLog.leaves(after)
        return (a.keys + b.keys).distinct().mapNotNull { path ->
            val was = a[path]
            val now = b[path] ?: return@mapNotNull null
            if (DecisionLaw.sameValue(was, now)) null else SettingChange(at, path, was, now)
        }
    }
}
