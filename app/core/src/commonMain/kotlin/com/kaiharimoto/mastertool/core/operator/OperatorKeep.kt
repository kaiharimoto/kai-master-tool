package com.kaiharimoto.mastertool.core.operator

import com.kaiharimoto.mastertool.core.ai.crew.Unwatched
import com.kaiharimoto.mastertool.core.ai.crew.CrewWrite
import com.kaiharimoto.mastertool.core.ai.crew.Taint
import com.kaiharimoto.mastertool.core.ai.evidence.Evidence
import com.kaiharimoto.mastertool.core.ai.evidence.Numbers
import com.kaiharimoto.mastertool.core.ai.evidence.Proven
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookEdits
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Draft
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftCodec
import kotlinx.serialization.json.Json

/**
 * Claude's Keep of a write that read from outside the app (K6, kai's word of 2026-12-07: "have claude be the judge on keeping
 * even for outside sources, but they must be verified"). Claude at your desk may Keep a tainted crew write or Heavy Swarm draft
 * only when **code** finds it verified — never Claude's word or Ai's:
 * - a guide entry: every number in it has a CHECKED proof in the evidence ledger by the app's own tools (not quoted, not an
 *   estimate, not stale or contradicted, not Ai's code or a World script), computed on the deck as it is;
 * - a playbook entry: a current check — a run on this version of the deck ([Play.check] read through [Play.trust]) — or, for
 *   a swarm draft, an engine run that passed on the entry as it stands;
 * - and nothing a check cannot attach to: plain prose, a removal, a deck's notes or a web's, a code file.
 *
 * Anything else stays kai's own Keep, refused with what would verify it. An untainted write is the operator's as K.2 has it.
 * Ai itself never keeps a tainted write: this is the operator's alone.
 *
 * **A crew's write, read** (kai, 2026-12-08: "change both"): a crew's write that really read from outside and is not verified
 * is Claude's to keep after Claude's own read of it ([readFirst], which every tainted Keep needs) — a Keep of what Claude
 * read, said so in the journal ("read, not verified"), with no proof, setting no check and raising no trust. Not so for a
 * Heavy Swarm draft ([draft]), nor a write whose conversation this desk does not know ([Unwatched]): those stay
 * verified-only. Pure.
 */
object OperatorKeep {
    /** The verdict: kept by Claude ([ok]) on [proofs], or kai's own Keep and [why]. */
    data class Verdict(val ok: Boolean, val why: String = "", val proofs: List<String> = emptyList(), val unverified: List<String> = emptyList()) {
        /** What a refusal says to Claude. */
        val said: String get() = OperatorCodes.say(OperatorCodes.LAW, why)

        /** What the journal keeps beside the Keep: who decided, and what it rested on. */
        val journal: String get() = "Claude, for you at the desk" + when {
            unverified.isNotEmpty() -> "; read, not verified (${Taint.words(unverified)})"
            proofs.isEmpty() -> ""
            else -> "; verified: " + proofs.joinToString("; ")
        }
    }

    private val ok = Verdict(true)

    private fun no(sources: List<String>, what: String) = Verdict(
        false,
        "This write read from outside the app (${Taint.words(sources)}), so Claude keeps it only when the app has verified it, " +
            "and $what. It is kai's own Keep until then. Undo stays open.",
    )

    /**
     * [w], a crew's write: untainted, Claude's to keep as ever; tainted, kept only when verified. [ledger] is the evidence
     * ledger of its deck, [prints] the deck's prints as it is now (empty when it could not be read: nothing is then current),
     * [unknown] what this desk does not know of the write's conversation ([Unwatched]): judged as taint here, and only here.
     */
    fun crewWrite(w: CrewWrite, ledger: List<Proven>, prints: Set<String>, unknown: Set<Unwatched> = emptySet()): Verdict {
        // What Claude judges is the write's real taint and what this desk does not know of its conversation (the review of
        // G2, C (b)): a write in a conversation begun before this build, or arrived from another device, is verified first.
        val sources = Unwatched.forClaude(w.outside, unknown)
        if (sources.isEmpty()) return ok
        val judged = verified(w, sources, ledger, prints)
        // Read, not verified (kai, 2026-12-08): only for what really read from outside on a conversation this desk knows.
        // Words are Claude's to weigh once read; Ai's code (the code library's manifest, the one whole-file write) never is.
        return if (!judged.ok && unknown.isEmpty() && w.kind != CrewWrite.FILE) Verdict(true, unverified = sources) else judged
    }

    /** Whether code finds [w] verified: its proofs, or why not. */
    private fun verified(w: CrewWrite, sources: List<String>, ledger: List<Proven>, prints: Set<String>): Verdict {
        val kind = w.resource.substringBefore(':')
        return when (w.kind) {
            CrewWrite.MEMORY -> when {
                kind != "guide" -> no(sources, "${w.resource}'s entries are not judged by the evidence ledger: nothing a check attaches to")
                w.removed.isNotEmpty() -> no(sources, "it takes guide entries out: a removal has nothing a check attaches to")
                w.added.isEmpty() -> no(sources, "it adds nothing a check attaches to")
                else -> {
                    val proofs = ArrayList<String>()
                    w.added.forEach { e -> entry(e, ledger, prints)?.let { return no(sources, it) } ?: proofs.addAll(proofsOf(e, ledger)) }
                    Verdict(true, proofs = proofs.distinct())
                }
            }
            CrewWrite.PLAYBOOK -> {
                if (w.entries.isEmpty()) return no(sources, "it changes no entry a check attaches to")
                val proofs = ArrayList<String>()
                w.entries.forEach { c ->
                    val after = c.after ?: return no(sources, "it takes playbook entry ${c.id} out: a removal has nothing a check attaches to")
                    val play = runCatching { json.decodeFromString(Play.serializer(), after) }.getOrNull()
                        ?: return no(sources, "playbook entry ${c.id} could not be read")
                    play(play, prints)?.let { return no(sources, it) }
                    proofs += checkOf(play)
                }
                Verdict(true, proofs = proofs)
            }
            CrewWrite.BOOK -> no(sources, "it writes chapters of the guide book: prose has nothing a check attaches to")
            else -> no(sources, "it writes ${w.resource} whole: nothing a check attaches to")
        }
    }

    /**
     * [d], a Heavy Swarm draft (the gates run again at its Keep, as they do for kai): untainted, Claude's as ever; tainted, kept
     * only when every entry it would leave is verified — a current check on it, or an engine run that passed on it as it stands
     * on this version of the deck.
     */
    fun draft(d: Draft, prints: Set<String>): Verdict {
        if (!d.outsideSourced) return ok
        if (d.ops.isEmpty()) return no(d.outside, "it leaves no entry a check attaches to")
        val proofs = ArrayList<String>()
        d.ops.forEach { op ->
            val play = DraftCodec.play(op.after) ?: return no(d.outside, "its entry ${op.id} could not be read")
            // The draft's own engine run on the entry as it stands, made on this version of the deck (§5.2); else its check.
            val ran = d.passing(op).firstOrNull { r -> r.check?.deck?.let { it.isNotBlank() && it in prints } == true }
            when {
                ran != null -> proofs += "${op.id}: ${ran.kind} run ${ran.n} passed on this version of the deck"
                play(play, prints) == null -> proofs += checkOf(play)
                else -> return no(d.outside, "its entry ${op.id} has no run or check on this version of the deck: run it (playbook_check) first")
            }
        }
        return Verdict(true, proofs = proofs)
    }

    /** Why guide entry [e] is not verified, or null when it is. */
    private fun entry(e: String, ledger: List<Proven>, prints: Set<String>): String? {
        val claims = Numbers.claimed(e)
        if (claims.isEmpty()) return "“${e.take(80)}” has no number a check computed: prose from outside has nothing a check attaches to"
        val record = ledger.lastOrNull { it.entry == e } ?: return "“${e.take(80)}” has no proof in the evidence ledger: compute its numbers first (hand_odds, calculate, an instrument)"
        return when {
            record.status != Proven.Status.CHECKED -> "“${e.take(80)}” is ${record.status.name.lowercase()} in the evidence ledger, not checked: compute its numbers on the deck as it is"
            record.proofs.isEmpty() -> "“${e.take(80)}” has no proof in the evidence ledger"
            record.proofs.any { it.code.isNotEmpty() || it.tool in Evidence.SCRIPT_TOOLS } -> "“${e.take(80)}” rests on Ai's own code or a World script, never a check of the app's"
            record.proofs.any { it.deck.isNotBlank() && it.deck !in prints } -> "“${e.take(80)}” was computed on another version of the deck: check it again"
            else -> null
        }
    }

    private fun proofsOf(e: String, ledger: List<Proven>): List<String> =
        ledger.lastOrNull { it.entry == e }?.proofs.orEmpty().map { p -> "${p.tool} (${p.input.take(60)})" }

    /** Why playbook entry [p] is not verified, or null when it carries a current check. */
    private fun play(p: Play, prints: Set<String>): String? {
        if (p.check == null) return "playbook entry ${p.id} has no check: run it (playbook_check) on the deck first"
        if (prints.isEmpty()) return "the deck could not be read, so no check of playbook entry ${p.id} can be called current"
        val now = PlaybookEdits.unproveStale(Playbook("", listOf(p)), prints).entries.single()
        return when {
            !now.checked -> "playbook entry ${p.id}'s check is not of this version of it, or of the deck: run it again"
            now.trust != Play.Confidence.VERIFIED -> "playbook entry ${p.id} is ${now.trust.word}, not verified"
            else -> null
        }
    }

    private fun checkOf(p: Play): String = p.check?.let { "${p.id}: ${it.tool} check at ${it.at}" } ?: p.id

    /**
     * Claude's own read of what it keeps (the target lock's rule, here for every tainted Keep): a read of [targets] in
     * [calls] made after [since] (when the write was made), or why not.
     */
    fun readFirst(targets: Set<String>, since: Long, calls: List<OperatorCall>): String? =
        if (calls.any { c -> c.ok && c.at > since && c.reads.any { it in targets } }) null
        else "Read it yourself first: this write came from outside the app, and a Keep is never taken on anyone's word for what " +
            "it holds (desk_runs with its id, or desk_read of its log)."

    private val json = Json { ignoreUnknownKeys = true }
}
