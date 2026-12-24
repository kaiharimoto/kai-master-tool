package com.kaiharimoto.neue.ai

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals

/** What a guide's window on Android says its two pages may do ([GUIDE_POLICY]): what the page itself says, and no more. */
class GuidePolicyTest {
    private val root = generateSequence(File("").absoluteFile) { it.parentFile }.first { File(it, "neue/src").isDirectory }

    @Test
    fun theWindowSaysWhatThePageSays() {
        val home = File(root, "neue/src/commonMain/composeResources/files/guide/home.html").readText()
        val own = home.substringAfter("Content-Security-Policy\" content=\"").substringBefore('"')
        assertEquals("$own; webrtc 'block'", GUIDE_POLICY)
    }

    @Test
    fun bothPagesAreAnsweredWithIt() {
        val window = File(root, "neue/src/androidMain/kotlin/com/kaiharimoto/neue/ai/GuidePreview.android.kt").readText()
        assertEquals(1, window.split("mapOf(\"Content-Security-Policy\" to GUIDE_POLICY)").size - 1)
        assertEquals(1, window.split("WebResourceResponse(\"text/html\"").size - 1, "one way for a page to be answered")
    }
}
