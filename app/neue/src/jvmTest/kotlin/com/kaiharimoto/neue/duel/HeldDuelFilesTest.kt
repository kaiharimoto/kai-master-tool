package com.kaiharimoto.neue.duel

import com.kaiharimoto.mastertool.core.duel.HouseRulingCodec
import com.kaiharimoto.mastertool.core.duel.ai.Combo
import com.kaiharimoto.mastertool.core.duel.ai.ComboCodec
import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout

/**
 * A deck's combos and the house rulings, there and not to be read just now, are never taken for none and written over with one
 * change alone (B430). A link to a file nobody may read stands for one another program holds.
 */
class HeldDuelFilesTest {
    private val nobodys = File("/proc/self/mem")

    private suspend fun until(done: () -> Boolean) = withTimeout(20_000) { while (!done()) delay(10) }

    private fun hold(f: File) {
        f.renameTo(File(f.path + ".aside"))
        Files.createSymbolicLink(f.toPath(), nobodys.toPath())
    }

    private fun letGo(f: File) {
        assertTrue(Files.isSymbolicLink(f.toPath()), "${f.name} is as it was")
        f.delete()
        File(f.path + ".aside").renameTo(f)
    }

    @Test
    fun aComboIsNeverWrittenOverCombosThatCannotBeRead() = runBlocking {
        if (!nobodys.exists()) return@runBlocking
        val dir = Files.createTempDirectory("held").toFile()
        withContext(Dispatchers.Main) {
            val duels = Duels(dir)
            assertNotNull(duels.changeCombos("d1") { it.copy(combos = it.combos + Combo("c1", "First line", "d1")) })
            val f = File(dir, ComboCodec.path("d1"))
            hold(f)
            assertNull(duels.changeCombos("d1") { it.copy(combos = it.combos + Combo("c2", "Second line", "d1")) })
            var refused: String? = null
            duels.saveSpan("d1", "A span", emptyList(), listOf("end"), refused = { refused = it }) { refused = "kept" }
            until { refused != null }
            assertEquals(DuelCombos.HELD, refused)
            letGo(f)
            duels.changeCombos("d1") { it.copy(combos = it.combos + Combo("c2", "Second line", "d1")) }
            assertEquals(listOf("First line", "Second line"), duels.combos("d1").combos.map { it.name })
            // Nor over what this version cannot read.
            f.writeText("{ not this version's")
            assertNull(duels.changeCombos("d1") { it })
            assertEquals("{ not this version's", f.readText())
        }
    }

    /** One that cannot be written (a full disk) is not shown as kept, and is said. */
    @Test
    fun aRulingThatCannotBeWrittenIsNotShownAsKept() = runBlocking {
        val dir = Files.createTempDirectory("held").toFile()
        val f = File(dir, HouseRulingCodec.PATH)
        withContext(Dispatchers.Main) {
            val duels = Duels(dir)
            duels.keepRuling(null, null, "Dice pick who starts")
            duels.rulingsSettled()
            val inTheWay = File(f.parentFile, ".${f.name}.tmp")
            assertTrue(inTheWay.mkdirs())
            duels.keepRuling(null, null, "Best of three")
            duels.rulingsSettled()
            assertEquals(listOf("Dice pick who starts"), duels.rulings.rulings.map { it.text })
            assertTrue("could not be written" in duels.problem.orEmpty(), duels.problem)
            assertTrue(inTheWay.delete())
            duels.keepRuling(null, null, "Best of three")
            duels.rulingsSettled()
        }
        assertEquals(listOf("Dice pick who starts", "Best of three"), HouseRulingCodec.decode(f.readText()).rulings.map { it.text })
    }

    @Test
    fun aRulingIsNeverWrittenOverRulingsThatCannotBeRead() = runBlocking {
        if (!nobodys.exists()) return@runBlocking
        val dir = Files.createTempDirectory("held").toFile()
        val f = File(dir, HouseRulingCodec.PATH)
        fun kept() = runCatching { HouseRulingCodec.decode(f.readText()).rulings.map { it.text } }.getOrDefault(emptyList())
        withContext(Dispatchers.Main) {
            val first = Duels(dir)
            first.keepRuling(null, null, "Dice pick who starts")
            until { kept().size == 1 }
            hold(f)
            val duels = Duels(dir)
            duels.keepRuling(null, null, "Best of three")
            until { duels.problem != null }
            assertTrue("nothing was written" in duels.problem.orEmpty(), duels.problem)
            assertEquals(emptyList(), duels.rulings.rulings)
            letGo(f)
            // Rulings never read here are kept too: one made before they were loaded is added to them.
            duels.keepRuling(null, null, "Best of three")
            until { kept().size == 2 }
            until { duels.rulings.rulings.size == 2 }
            assertEquals(listOf("Dice pick who starts", "Best of three"), kept())
        }
    }
}
