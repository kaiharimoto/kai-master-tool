package com.kaiharimoto.neue

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.offline.WorkReadout
import com.kaiharimoto.neue.ai.openBook
import com.kaiharimoto.neue.builder.BuilderBar
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.shell.PhoneBar
import com.kaiharimoto.neue.shell.TitleBar
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

@OptIn(ExperimentalTestApi::class)
class BuilderBarTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun finish() = scope.cancel()

    private fun ComposeUiTest.fits(vararg words: String) {
        for (word in words) {
            val layout = mutableListOf<TextLayoutResult>()
            onNodeWithText(word, useUnmergedTree = true).assertIsDisplayed()
                .performSemanticsAction(SemanticsActions.GetTextLayoutResult) { it(layout) }
            assertFalse(layout.single().isLineEllipsized(0), word)
        }
    }

    @Test
    fun resizingWithALongNameKeepsGuideAndFullScreenAndMovesOnlySecondaryTools() = runComposeUiTest {
        val h = TestHolders.make(scope)
        h.neue.update(persist = false) { it.copy(ai = it.ai.copy(enabled = false)) }
        h.builder.newDeck()
        h.builder.rename("A deliberately long deck name ".repeat(5))
        val saved = CompletableDeferred<String>()
        h.builder.save(quiet = true) { saved.complete(it) }
        val id = runBlocking { withTimeout(5000L) { saved.await() } }
        val width = mutableStateOf(1920.dp)
        setContent {
            // Fit the wide desktop in the headless host while retaining the same logical widths.
            CompositionLocalProvider(LocalDensity provides Density(0.5f)) {
                NuTheme(NuLook.LIGHT) {
                    TitleBar(h.neue, "1.2.3", {}, { h.neue.immersive = !h.neue.immersive },
                        modifier = Modifier.width(width.value), edged = true,
                        work = WorkReadout("Art", "23/27", null, "Downloading pictures"),
                    ) { BuilderBar(h) }
                }
            }
        }
        fits("Guide", "Undo", "Redo", "History", "Import", "Export", "Picture", "Auto save")
        onNodeWithContentDescription("format").assertIsDisplayed()
        onNodeWithText("OCG").assertDoesNotExist()
        onNodeWithText("Genesys").assertDoesNotExist()
        onNodeWithText("Guide").performClick()
        runOnIdle {
            assertEquals(id, h.neue.reading)
            h.neue.reading = null
            width.value = 960.dp
        }
        fits("Guide", "Undo", "Redo", "More", "Update")
        onNodeWithContentDescription("Full screen").assertIsDisplayed().performClick()
        onNodeWithContentDescription("Leave full screen").assertIsDisplayed()
        onNodeWithText("More").performClick()
        runOnIdle {
            val labels = h.neue.menu!!.entries.map { it.label }
            assertTrue(labels.containsAll(listOf("Import", "Export", "Picture")))
            assertFalse("Undo" in labels)
        }
    }

    @Test
    fun tabletKeepsTheMenuReachableWithAnUpdateAndActiveDownloads() = runComposeUiTest {
        val h = TestHolders.make(scope)
        h.neue.form = FormFactor.TABLET
        h.neue.touchOverride = true
        setContent {
            CompositionLocalProvider(LocalDensity provides Density(1f, 1.15f), LocalTouchFirst provides true) {
                NuTheme(NuLook.LIGHT) {
                    TitleBar(h.neue, "1.2.3", {}, modifier = Modifier.width(600.dp), edged = true,
                        work = WorkReadout("Art", "13,880/14,709", 0.94f, "Downloading pictures"),
                        trailing = { Box(Modifier.size(32.dp)) },
                    ) { BuilderBar(h) }
                }
            }
        }
        fits("Guide", "More", "Update")
        onNodeWithContentDescription("Full screen").assertIsDisplayed()
        onNodeWithText("More").performClick()
        runOnIdle {
            val entries = h.neue.menu!!.entries
            val labels = entries.map { it.label }
            assertTrue(labels.containsAll(listOf("Undo", "Redo", "Import", "Export", "Legality")))
            assertFalse("Picture" in labels)
            entries.single { it.label.startsWith("Play:") }.onClick!!.invoke()
            assertEquals(listOf("TCG", "OCG", "Genesys"), h.neue.menu!!.entries.map { it.label })
        }
    }

    @Test
    fun phoneKeepsGuideBesideAnUpdateAndOffersThePairUnderMore() = runComposeUiTest {
        val h = TestHolders.make(scope)
        h.neue.form = FormFactor.PHONE
        h.neue.touchOverride = true
        h.builder.newDeck()
        val width = mutableStateOf(320.dp)
        setContent {
            CompositionLocalProvider(LocalPhone provides true, LocalTouchFirst provides true) {
                NuTheme(NuLook.LIGHT) {
                    PhoneBar(h.neue, h.builder, "1.2.3", {}, { h.ai.openBook() }, h::phoneMenu,
                        modifier = Modifier.width(width.value), working = true, ai = { Box(Modifier.size(40.dp)) })
                }
            }
        }
        fits("Guide", "More", "Update")
        onNodeWithText("Guide").performClick()
        runOnIdle {
            assertNull(h.neue.reading)
            assertEquals("Save the deck first to open its guide", h.neue.note?.message)
        }
        onNodeWithText("More").performClick()
        runOnIdle {
            val labels = h.neue.menu!!.entries.map { it.label }
            assertEquals(listOf("Undo", "Redo"), labels.take(2))
            assertTrue(labels.containsAll(listOf("Import", "Export")))
            assertFalse("Picture" in labels)
            h.neue.menu = null
            width.value = 720.dp
        }
        fits("Guide", "Undo", "Redo", "More", "Update")
    }
}
