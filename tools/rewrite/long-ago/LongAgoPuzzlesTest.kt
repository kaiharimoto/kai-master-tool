package com.kaiharimoto.mastertool.core.duel

import com.kaiharimoto.mastertool.core.duel.mapper.puzzle.MapPuzzle
import com.kaiharimoto.mastertool.core.duel.mapper.puzzle.MapPuzzles
import java.io.File
import kotlin.test.Test

/** The puzzles a release keeps (Phase M4 on), and how this one reads them. */
class LongAgoPuzzlesTest {
    @Test
    fun puzzlesKeptAndRead() {
        val folder = File(System.getenv("NEUE_LONG_AGO") ?: return)
        val duel = File(folder, "kept/duel")
        if (System.getenv("NEUE_LONG_AGO_DOES") == "write") for (f in folder.listFiles()!!.filter { it.extension == "duel" }) {
            val n = f.nameWithoutExtension
            val r = DuelCodec.decode(f.readText())!!
            val g = DuelGame.of(r)
            for (at in r.entries.size downTo 14) {
                val game = DuelGame.of(r.copy(cursor = at))
                if (MapPuzzles.refusal(game) != null) continue
                val p = MapPuzzles.of(game, "seat", MapPuzzle().goal, "p$n", "Example puzzle $n", "The duel in play", 1000L) ?: continue
                File(duel, MapPuzzles.path(p.id)).apply { parentFile.mkdirs() }.writeText(MapPuzzles.encode(p))
                break
            }
            check(g.entries.size == r.entries.size)
        }
        val all = File(duel, "puzzles").listFiles().orEmpty().sortedBy { it.name }
        File(folder, "puzzles." + System.getenv("NEUE_LONG_AGO_AS")).writeText(all.joinToString("\n") { f ->
            val p = MapPuzzles.decode(f.readText())
            f.name + "\t" + (p?.let { MapPuzzles.position(it) + "\t" + MapPuzzles.encode(it) } ?: "unread")
        } + "\n")
    }
}
