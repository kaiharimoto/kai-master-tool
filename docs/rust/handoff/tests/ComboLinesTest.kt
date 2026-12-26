// Not part of the app's tests: `combo_lines.rs` beside this says what it is. Put in app/core/src/jvmTest/kotlin/com/kaiharimoto/mastertool/core/duel/;
// with LINES set to the file that wrote, its answer is beside that, in *.told.txt. It runs in the tree of neue-v1.3.6 as well.
package com.kaiharimoto.mastertool.core.duel

import com.kaiharimoto.mastertool.core.duel.ai.ComboRunner
import kotlinx.serialization.json.*
import java.io.File
import kotlin.test.Test

class ComboLinesTest {
    private val many = DuelCatalog { c ->
        when (c) {
            1 -> DuelCardInfo("Paper Lantern", CardKind.MONSTER); 2 -> DuelCardInfo("Paper Kite", CardKind.MONSTER)
            3 -> DuelCardInfo("Quiet Bell", CardKind.SPELL); 4 -> DuelCardInfo("Slow Trap", CardKind.TRAP)
            5 -> DuelCardInfo("Old Field", CardKind.FIELD_SPELL); 6 -> DuelCardInfo("Tall Kite", CardKind.EXTRA_MONSTER)
            else -> DuelCardInfo("Hidden Thing $c", if (c % 2 == 0) CardKind.MONSTER else CardKind.TRAP)
        }
    }
    private fun seen(s: DuelState): String {
        val all = s.cards.values.map { c ->
            val p = s.placeOf(c.uid)
            val at = when (p) { is Place.Pile -> "${p.seat} ${p.kind}"; is Place.Zone -> "${p.seat} ${p.kind} ${p.index}"; else -> "$p" }
            val pos = if (p is Place.Zone || (p is Place.Pile && p.kind == PileKind.BANISHED)) "${c.pos}" else ""
            "${c.code} $at $pos"
        }.sorted()
        return "$all ${s.chain.map { l -> l.uid?.let { s.cards[it]?.code } }} ${s.seats.map { it.lp }}"
    }
    @Test
    fun lines() {
        val me = System.getenv("SEAT")?.toInt() ?: 0
        var n = 0; var good = 0; var worse = 0; var better = 0; val said = mutableListOf<String>()
        Json.parseToJsonElement(File(System.getenv("LINES")).readText()).jsonArray.forEach { e ->
            val o = e.jsonObject
            fun game(k: String) = DuelGame.of(DuelCodec.decode(o.getValue(k).toString())!!)
            val from = game("from").state; val to = game("to").state
            val steps = o.getValue("steps").jsonArray.map { it.jsonPrimitive.content }
            val run = ComboRunner.plan(from, me, steps, many, 0L)
            val got = if (!run.ok) "UNREAD ${run.problem}" else {
                var s = from
                run.steps.forEach { (_, a) -> a.forEach { x -> s = (DuelRules.apply(s, x, me) as Outcome.Ok).state } }
                seen(s)
            }
            val same = got == seen(to); val rust = o.getValue("same").jsonPrimitive.boolean
            n++; if (same) good++
            if (rust && !same) { worse++; if (said.size < 14) said += "$steps ${got.takeIf { it.startsWith("UNREAD") } ?: "another line"}" }
            if (!rust && same) better++
        }
        File(System.getenv("LINES") + ".told.txt").writeText("lines $n good $good; Rust plays and this does not: $worse; the other way: $better\n" + said.joinToString("\n"))
    }
}
