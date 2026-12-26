package com.kaiharimoto.neue

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.style.ResolvedTextDirection
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.kaiharimoto.neue.platform.EnglishFormats
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.LocalNuText
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import com.kaiharimoto.neue.theme.NuType
import java.io.File
import java.text.SimpleDateFormat
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.util.Date
import java.util.Locale
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** The app is English: on a system in another language its windows are not mirrored (B578), nor its numbers and dates written otherwise (B579). */
@OptIn(ExperimentalTestApi::class)
class OtherLanguagesTest {
    private val was = Locale.getDefault(Locale.Category.FORMAT)

    @AfterTest
    fun back() = Locale.setDefault(Locale.Category.FORMAT, was)

    /** Compose takes the direction from the system's language, as here from a window in Arabic. */
    @Test
    fun aWindowIsReadFromTheLeft() = runComposeUiTest {
        setContent {
            CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Rtl) {
                NuTheme(NuLook.LIGHT) {
                    Row(Modifier.size(300.dp, 40.dp)) {
                        BasicText("First", Modifier.testTag("first"))
                        BasicText("Last", Modifier.testTag("last"))
                    }
                }
            }
        }
        assertTrue(onNodeWithTag("first").getUnclippedBoundsInRoot().left < onNodeWithTag("last").getUnclippedBoundsInRoot().left)
    }

    /** What a person writes is read from its own side, in a text and in a field: a made-up sentence, "two cards here." */
    @Test
    fun whatAPersonWritesIsReadFromItsOwnSide() = runComposeUiTest {
        val arabic = "بطاقتان هنا."
        val written = mutableStateOf("")
        val laid = mutableMapOf<String, ResolvedTextDirection>()
        setContent {
            NuTheme(NuLook.LIGHT) {
                Column(Modifier.size(300.dp, 200.dp)) {
                    BasicText(written.value, style = LocalNuText.current, onTextLayout = { laid["text"] = it.getParagraphDirection(0) })
                    BasicText(written.value, style = NuType.code(LocalNuFonts.current), onTextLayout = { laid["code"] = it.getParagraphDirection(0) })
                    Field(written.value, {}, Modifier.testTag("field"))
                }
            }
        }
        for ((words, side) in listOf(arabic to ResolvedTextDirection.Rtl, "Two cards here." to ResolvedTextDirection.Ltr, "40 / 15" to ResolvedTextDirection.Ltr)) {
            written.value = words
            waitForIdle()
            val field = mutableListOf<TextLayoutResult>()
            onNode(hasSetTextAction()).fetchSemanticsNode().config[SemanticsActions.GetTextLayoutResult].action?.invoke(field)
            assertEquals(listOf(side, side, side), listOf(laid["text"], laid["code"], field.single().getParagraphDirection(0)), words)
        }
        val slides = File("src/sharedMain/kotlin/com/kaiharimoto/neue/present/paint/SlidePaint.kt").readText()
        assertEquals(5, Regex("textDirection = TextDirection\\.Content").findAll(slides).count(), "a slide's words, its cells, tabs and figures, and one written in place")
    }

    @Test
    fun soAreThoseDrawnWithoutTheTheme() = runComposeUiTest {
        setContent {
            CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Rtl) {
                Box(Modifier.size(800.dp, 600.dp)) { CrashReport("made up") {} }
            }
        }
        assertTrue(onNodeWithText("Copy").getUnclippedBoundsInRoot().left < onNodeWithText("Continue →").getUnclippedBoundsInRoot().left)
        val source = File("src/jvmMain/kotlin/com/kaiharimoto/neue/CrashReport.kt").readText()
        assertEquals(3, Regex("internal fun \\w+\\((?!label)").findAll(source).count(), "each window's, and not the button in them")
        assertEquals(3, Regex("internal fun .*\\) = FromTheLeft \\{").findAll(source).count())
        assertTrue("android:supportsRtl=\"false\"" in File("../androidApp/src/main/AndroidManifest.xml").readText(), "and Android's, whole")
    }

    @Test
    fun numbersAndDatesAreEnglish() {
        val day = LocalDate.of(2026, 12, 5)
        for (of in listOf("ar-EG", "fa-IR", "tr-TR", "de-DE", "th-TH-u-ca-buddhist", "ja-JP")) {
            Locale.setDefault(Locale.Category.FORMAT, Locale.forLanguageTag(of))
            EnglishFormats.keep()
            assertEquals("12,345 3.50 7", "%,d %.2f %d".format(12_345, 3.5, 7), of)
            assertEquals("5 Dec", DateTimeFormatter.ofPattern("d MMM").format(day), of)
            assertTrue(SimpleDateFormat("d MMM yyyy").format(Date(1_796_472_000_000)).endsWith("Dec 2026"), of)
        }
        val main = File("src/jvmMain/kotlin/com/kaiharimoto/neue/Main.kt").readText()
        assertTrue(Regex("fun main\\(\\) \\{\\s+EnglishFormats\\.keep\\(\\)").containsMatchIn(main), "before anything is written")
        val android = File("../androidApp/src/main/kotlin/com/kaiharimoto/mastertool/MasterToolApplication.kt").readText()
        assertEquals(2, Regex("super\\.on(Create|ConfigurationChanged)\\([^)]*\\)\\s+EnglishFormats\\.keep\\(\\)").findAll(android).count(), "and again where Android puts the system's back")
    }
}
