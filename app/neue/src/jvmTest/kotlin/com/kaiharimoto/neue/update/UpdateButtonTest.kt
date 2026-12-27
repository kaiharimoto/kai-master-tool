package com.kaiharimoto.neue.update

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals

/** B1138: at the first update on Android the person was told to press "Install" again, and the button there is "Download". */
class UpdateButtonTest {
    @Test
    fun whatIsToBePressedAgainIsCalledAsItsButtonIs() {
        val said = Regex("""then press (\S+) again""").findAll(File("src/androidMain/kotlin/com/kaiharimoto/neue/platform/Download.android.kt").readText())
        assertEquals(listOf("\$FETCH_UPDATE"), said.map { it.groupValues[1] }.toList())
        assertEquals(1, Regex("""if \(inPlace\) "Install" else FETCH_UPDATE""").findAll(File("src/sharedMain/kotlin/com/kaiharimoto/neue/NeueApp.kt").readText()).count())
    }
}
