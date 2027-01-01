package com.kaiharimoto.mastertool.core.duel

import java.io.File
import kotlin.test.Test

/** The house rulings a release keeps (from 1.0.79). */
class LongAgoRulingsTest {
    @Test
    fun rulingsKept() {
        val folder = File(System.getenv("NEUE_LONG_AGO") ?: return)
        val file = File(folder, "kept/duel").apply { mkdirs() }.resolve(HouseRulingCodec.PATH)
        if (System.getenv("NEUE_LONG_AGO_DOES") == "on") {
            val had = HouseRulingCodec.decode(file.readText())
            val one = HouseRuling("k${had.rulings.size}", "agreed again", 900000004, "Example Card 4", 2000L)
            file.writeText(HouseRulingCodec.encode(had.add(one)))
            check(HouseRulingCodec.decode(file.readText()).rulings.size == had.rulings.size + 1)
        }
        if (System.getenv("NEUE_LONG_AGO_DOES") != "write") return
        val book = HouseRulingBook()
            .add(HouseRuling("r1", "no free zone, can't activate “é”", 900000003, "Example Card 3", 1000L))
            .add(HouseRuling("r2", "a timeout is a loss"))
        file.writeText(HouseRulingCodec.encode(book))
    }
}
