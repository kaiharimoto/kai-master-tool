package com.kaiharimoto.mastertool.core.ai.swarm.keep

import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.ai.playbook.Step

/** Drafts and playbooks for Heavy Swarm's keep tests. */
internal object Fx {
    const val DECK = "deck-1"

    fun line(id: String = "line-9", title: String = "Arianna into Big Welcome", body: String = "Normal Summon Arianna, search Big Welcome, then play it.", sources: List<Source> = listOf(Source("course 1 §3"))) = Play(
        id = id, kind = Play.Kind.LINE, title = title, body = body,
        cards = listOf("Arianna the Labrynth Servant", "Labrynth Labyrinth"),
        needs = listOf("Arianna the Labrynth Servant"),
        steps = listOf(Step("Arianna the Labrynth Servant", "Normal Summon", "Arianna on the field"), Step("Arianna the Labrynth Servant", "search Big Welcome Labrynth", "Big Welcome in hand")),
        endBoard = "Arianna, Big Welcome set", sources = sources,
    )

    fun personal(id: String = "line-2") = line(id, "Open with Arianna", "Always open with Arianna going first.", listOf(Source("the person, 2026-12-01")))

    fun book(vararg plays: Play) = Playbook(DECK, plays.toList(), next = 10)

    fun run(op: DraftOp, ok: Boolean = true, n: Int = 1) = DraftRun(n, "playbook_check", op.id, DraftCodec.play(op.after)!!.let(LinePrint::of), ok, if (ok) "verified" else "stopped at step 2")

    fun draft(vararg ops: DraftOp, runs: Boolean = true, outside: List<String> = emptyList()) = Draft(
        id = "d1", campaign = "c1", unit = "u1", task = "t1", role = "worker", resource = "playbook:$DECK", ops = ops.toList(),
        kind = "line", deck = DECK, outside = outside, runs = if (runs) ops.mapIndexed { i, op -> run(op, n = i + 1) } else emptyList(),
        writer = Who("conn-a", "anthropic", "claude-sonnet-5-5"),
    )

    val context get() = KeepGates.Context(book(), scope = setOf("playbook:$DECK"), now = 1_000L)
}
