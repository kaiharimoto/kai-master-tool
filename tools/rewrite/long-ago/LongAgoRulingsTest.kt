package com.kaiharimoto.mastertool.core.duel

import java.io.File
import kotlin.test.Test

/** The house rulings a release keeps (from 1.0.79). */
class LongAgoRulingsTest {
    @Test
    fun rulingsKept() {
        val folder = File(System.getenv("NEUE_LONG_AGO") ?: return)
        if (System.getenv("NEUE_LONG_AGO_DOES") != "write") return
        val book = HouseRulingBook()
            .add(HouseRuling("r1", "no free zone, can't activate “é”", 900000003, "Example Card 3", 1000L))
            .add(HouseRuling("r2", "a timeout is a loss"))
        File(folder, "kept/duel").apply { mkdirs() }.resolve(HouseRulingCodec.PATH).writeText(HouseRulingCodec.encode(book))
    }
}
