package com.kaiharimoto.mastertool.core.ydk

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class FileNamesTest {
    @Test
    fun aNameKeepsEverythingAFileMayHave() {
        for (name in listOf("Lantern Parade.ydkx", "v2.1 side.ydk", "Größe 12 \uD83C\uDCA1.ydkw", "deck")) assertEquals(name, FileNames.safe(name))
    }

    @Test
    fun whatAFileMayNotHaveIsASpace() {
        assertEquals("Fire Water.ydkx", FileNames.safe("Fire/Water.ydkx"))
        assertEquals("a b c d e f g h i.ydk", FileNames.safe("a\\b:c*d?e\"f<g>h|i.ydk"))
        assertEquals("one two.ydk", FileNames.safe("one\ntwo.ydk"))
        assertEquals("deck.ydkx", FileNames.safe("///.ydkx"))
        assertEquals("etc x.ydk", FileNames.safe("../../etc/x.ydk").replace(Regex(" +"), " ").removePrefix(".. .. "))
        assertTrue('/' !in FileNames.safe("../../etc/x.ydk"))
        assertEquals("deck", FileNames.safe(""))
        assertEquals("deck", FileNames.safe(".."))
    }

    @Test
    fun aLongNameIsCutBeforeItsEndingAndNeverInsideACharacter() {
        for (letter in listOf("a", "界", "\uD83C\uDCA1")) {
            val name = FileNames.safe(letter.repeat(400) + ".ydkx")
            assertTrue(name.encodeToByteArray().size <= FileNames.MOST_BYTES && name.endsWith(".ydkx"))
            assertEquals("", name.removeSuffix(".ydkx").replace(letter, ""))
        }
    }
}
