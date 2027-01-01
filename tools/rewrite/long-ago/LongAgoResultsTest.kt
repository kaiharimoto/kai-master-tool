package com.kaiharimoto.mastertool.core.duel

import com.kaiharimoto.mastertool.core.duel.record.DuelResult
import com.kaiharimoto.mastertool.core.duel.record.DuelResultCodec
import com.kaiharimoto.mastertool.core.duel.record.DuelResults
import java.io.File
import kotlin.test.Test

/** The finished duels a release keeps the results of (from 1.1.9), and what this one counts of them. */
class LongAgoResultsTest {
    @Test
    fun resultsKeptAndCounted() {
        val folder = File(System.getenv("NEUE_LONG_AGO") ?: return)
        val name = System.getenv("NEUE_LONG_AGO_AS")
        val duel = File(folder, "kept/duel")
        if (System.getenv("NEUE_LONG_AGO_DOES") == "write") for (f in folder.listFiles()!!.filter { it.extension == "duel" }) {
            val n = f.nameWithoutExtension.toInt()
            val g = DuelGame.of(DuelCodec.decode(f.readText())!!)
            val end = listOf(0 to DuelResult.LP, 1 to DuelResult.CONCEDE, null to DuelResult.DRAW)[n % 3]
            val r = DuelResults.of(g, 1000L * n, id = if (n % 8 == 0) "d$n-what-if" else "d$n", whatIf = n % 8 == 0, end = end) ?: continue
            File(duel, DuelResultCodec.path(r.id)).apply { parentFile.mkdirs() }.writeText(DuelResultCodec.encode(r))
        }
        // Those no player's duel makes here: between two Ai's, a script's, a series', the Lounge's, each with all it may say.
        if (System.getenv("NEUE_LONG_AGO_DOES") == "write") for ((i, kind) in listOf("ai-vs-ai", "scripted", "series", "lounge", "a later kind").withIndex()) {
            val seat = { k: Int -> """{"name":"Player $k","deckId":"d$k","deckName":"Deck $k","player":"ai","moves":{"ai":9,"table":1},"connection":"c$k","model":"made-up-$k","deckPrint":"p$k","noBrain":${k == 1},"byHand":{"normals":2,"tributes":1,"attacks":3}}""" }
            val text = """{"id":"k$i","duel":"d1","ended":${5000 + i},"created":4000,"seats":[${seat(0)},${seat(1)}],"first":1,"firstBy":"roll","rolls":[[3,4],[5,1]],"rollWinner":1,"choseFirst":true,"chosenBy":"ai","winner":${i % 2},"how":"limit","turns":7,"ai":{"seat":1,"knows":"auto","peeks":2,"moves":9,"forOther":1,"helped":1,"engine":"search-v0"},"net":true,"eyes":"seat","whatIf":false,"kind":"$kind","seed":77,"forkOf":"d2","said":"é “well”","series":"s1"}"""
            val r = DuelResultCodec.decode(text) ?: continue
            File(duel, DuelResultCodec.path(r.id)).apply { parentFile.mkdirs() }.writeText(DuelResultCodec.encode(r))
        }
        val all = File(duel, "records").listFiles().orEmpty().sortedBy { it.name }.map { it.name to DuelResultCodec.decode(it.readText()) }
        val read = all.joinToString("\n") { (file, r) -> file + "\t" + (r?.let { DuelResultCodec.encode(it).replace(Regex("\\n\\s*"), " ") } ?: "unread") }
        File(folder, "results.$name").writeText(read + "\n" + DuelResults.summary(all.mapNotNull { it.second }, whatIfs = true) + "\n")
    }
}
