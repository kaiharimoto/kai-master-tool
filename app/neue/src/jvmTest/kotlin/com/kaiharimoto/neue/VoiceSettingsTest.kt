package com.kaiharimoto.neue

import com.kaiharimoto.neue.platform.Voice
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse

/**
 * What the desk's Whisper is asked for, read with no model (B195): "Any language" never asks it to stop once it has named the
 * language, which writes no words at all.
 */
class VoiceSettingsTest {
    @Test
    fun aModelOfManyLanguagesNamesTheLanguageAndGoesOn() {
        val clips = listOf(false, true).map { Voice.clipSettings(anyLanguage = true, hints = "", command = it, seconds = 2.0) }
        val windows = listOf("", " ", "auto").map { Voice.windowSettings(anyLanguage = true, hints = "", language = it) }
        (clips + windows).forEach {
            assertEquals("auto", it.language)
            assertFalse(it.detectLanguage)
        }
        val chosen = Voice.windowSettings(anyLanguage = true, hints = "", language = "de")
        assertEquals("de", chosen.language)
        assertFalse(chosen.detectLanguage)
    }

    @Test
    fun anEnglishModelIsAskedForEnglish() {
        listOf(Voice.clipSettings(false, "", false, 2.0), Voice.clipSettings(false, "", true, 2.0), Voice.windowSettings(false, "", "de")).forEach {
            assertEquals("en", it.language)
            assertFalse(it.detectLanguage)
        }
    }
}
