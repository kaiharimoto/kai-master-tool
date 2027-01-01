package com.kaiharimoto.mastertool.core.duel

import com.kaiharimoto.mastertool.core.duel.ai.Combo
import com.kaiharimoto.mastertool.core.duel.ai.ComboBook
import com.kaiharimoto.mastertool.core.duel.ai.ComboCodec
import java.io.File
import kotlin.test.Test
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonArray

/** A release's combo books (from 1.0.76) and house rulings (from 1.0.79), written under `kept/duel/` where the app keeps them. */
class LongAgoLinesTest {
    @Test
    fun booksKept() {
        val folder = File(System.getenv("NEUE_LONG_AGO") ?: return)
        val duel = File(folder, "kept/duel").apply { mkdirs() }
        if (System.getenv("NEUE_LONG_AGO_DOES") == "on") for (deck in 0..1) {
            val file = File(duel, ComboCodec.path("d$deck"))
            val had = ComboCodec.decode(file.readText())
            val one = had.combos.last()
            file.writeText(ComboCodec.encode(ComboBook(had.combos + Combo("k${had.combos.size}", "Kept again", one.deckId, one.needs, one.steps, one.notes, 2000L))))
            check(ComboCodec.decode(file.readText()).combos.size == had.combos.size + 1)
        }
        if (System.getenv("NEUE_LONG_AGO_DOES") != "write") return
        for (deck in 0..1) {
            val combos = folder.listFiles()!!.filter { it.extension == "combo" }.sortedBy { it.nameWithoutExtension.toInt() }.filterIndexed { i, _ -> i % 2 == deck }.take(6)
            val book = combos.fold(ComboBook()) { b, f ->
                val n = f.nameWithoutExtension
                val steps = Json.parseToJsonElement(f.readText()).jsonArray.map { (it as JsonPrimitive).content }
                ComboBook(b.combos + Combo("c$n", "Example line $n “é”", "d$deck", listOf("Example Card 3"), steps, "notes\nof two lines", 1000L))
            }
            File(duel, ComboCodec.path("d$deck")).apply { parentFile.mkdirs() }.writeText(ComboCodec.encode(book))
        }
        File(duel, "replays").mkdirs()
        folder.listFiles()!!.filter { it.extension == "duel" }.forEach { f -> f.copyTo(File(duel, "replays/d${f.nameWithoutExtension}.json"), overwrite = true) }
    }
}
