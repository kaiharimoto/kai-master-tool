package com.kaiharimoto.mastertool.core.operator

import com.kaiharimoto.mastertool.core.ai.crew.CrewWrite
import com.kaiharimoto.mastertool.core.ai.proposals.Proposal
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalOp
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DecidedBy
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalEntry
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeepJournal
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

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

    /** Claude's own settings changes: each value a successful desk_set_prefs set, from its logged patch. */
    fun settings(calls: List<OperatorCall>, source: String): List<Decision> = calls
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
        append("decision; ask kai (desk_note). A record that names no one is read as kai's.\n")
        all.sortedByDescending { it.at }.forEach { d ->
            val held = d.who.kais && now - d.at < DecisionLaw.WINDOW_MS
            append("- ${day(d.at)} · ${d.kind} · ${d.outcome} · ${d.what.take(140)} · ${d.subject} · by ${d.who.words}")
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

    private fun recent(d: Decision, now: Long) = d.who.kais && now - d.at in 0 until WINDOW_MS

    private fun refusal(d: Decision, now: Long, doing: String): OperatorLock.Refusal {
        val days = ((now - d.at) / (24 * 3_600_000L)).coerceAtLeast(0)
        val whose = if (d.who == DecidedWho.UNKNOWN) "its record names no one, so it is read as kai's" else "kai decided it"
        return OperatorLock.Refusal(
            OperatorCodes.LAW,
            "$doing would reverse a decision of kai's: ${d.kind} \"${d.what.take(120)}\" ${d.outcome} $days days ago (${d.source} " +
                "${d.id}; $whose). Within ${WINDOW_MS / (24 * 3_600_000L)} days only kai reverses it: ask kai (desk_note).",
        )
    }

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

    /** Which way an edit moves a card: up, down, set to a count, or moved. */
    private enum class Way { UP, DOWN, SET, MOVE }

    private fun way(o: ProposalOp): Way = when (o.op.lowercase()) {
        "add" -> Way.UP
        "remove" -> Way.DOWN
        "set" -> if ((o.count ?: 1) == 0) Way.DOWN else Way.SET
        else -> Way.MOVE
    }

    private fun same(a: ProposalOp, b: ProposalOp) = a.card.trim().equals(b.card.trim(), ignoreCase = true)

    /** Whether [edit] does again what [declined] did: the same card the same way (a move to the same section). */
    private fun redoes(edit: ProposalOp, declined: ProposalOp): Boolean {
        if (!same(edit, declined)) return false
        val e = way(edit)
        val d = way(declined)
        return when {
            e == Way.MOVE || d == Way.MOVE -> e == d && edit.toSection.equals(declined.toSection, ignoreCase = true)
            else -> e == d || (e == Way.SET && d == Way.UP) || (e == Way.UP && d == Way.SET)
        }
    }

    /** Whether [edit] takes back what [applied] did: the same card the other way (a move back). */
    private fun undoes(edit: ProposalOp, applied: ProposalOp): Boolean {
        if (!same(edit, applied)) return false
        val e = way(edit)
        val a = way(applied)
        return when {
            e == Way.MOVE || a == Way.MOVE -> e == a && edit.toSection.equals(applied.section ?: "main", ignoreCase = true)
            else -> (e == Way.DOWN && a != Way.DOWN) || (e != Way.DOWN && a == Way.DOWN)
        }
    }

    /**
     * An edit of [deck] ([edits], `edit_deck`'s ops) that does again what kai declined, or takes back what kai applied, within
     * the window ([decisions] are the deck's proposals, [DecisionLog.proposals]).
     */
    fun deckEdit(deck: String, edits: List<ProposalOp>, decisions: List<Decision>, now: Long): OperatorLock.Refusal? {
        val mine = decisions.filter { it.kind == DecisionLog.PROPOSAL && it.subject == "deck:$deck" && recent(it, now) }
        for (d in mine.sortedByDescending { it.at }) {
            val hit = when (d.outcome) {
                Proposal.DECLINED -> edits.any { e -> d.ops.any { redoes(e, it) } }
                Proposal.APPLIED -> edits.any { e -> d.ops.any { undoes(e, it) } }
                else -> false
            }
            if (hit) return refusal(d, now, "This edit")
        }
        return null
    }

    /**
     * An undo of [deck] while its print is still the one kai's applied proposal left ([print]): the undo would take that
     * proposal back.
     */
    fun undo(deck: String, print: String?, decisions: List<Decision>, now: Long): OperatorLock.Refusal? {
        if (print.isNullOrEmpty()) return null
        val d = decisions.filter { it.kind == DecisionLog.PROPOSAL && it.subject == "deck:$deck" && it.outcome == Proposal.APPLIED && recent(it, now) }
            .maxByOrNull { it.at } ?: return null
        return if (d.print == print) refusal(d, now, "Undo") else null
    }

    /**
     * A settings [patch]: a value Claude set within the window ([decisions], [DecisionLog.settings]) that has moved since in
     * [current] — someone changed it, and nothing recorded who, so it is read as kai's — is kai's to set again (A3: "the same
     * change twice in 30 days goes to kai"). Turning the operator off is never held.
     */
    fun settings(patch: JsonObject, current: JsonObject, decisions: List<Decision>, now: Long): OperatorLock.Refusal? {
        if (!OperatorLock.prefsChange(patch)) return null
        val mine = decisions.filter { it.kind == DecisionLog.SETTING && now - it.at in 0 until WINDOW_MS }
        for ((path, _) in DecisionLog.leaves(patch)) {
            val last = mine.filter { it.subject == "pref:$path" }.maxByOrNull { it.at } ?: continue
            if (!sameValue(DecisionLog.at(current, path), last.value)) {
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
