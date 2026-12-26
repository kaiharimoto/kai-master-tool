package com.kaiharimoto.neue.pages

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runDesktopComposeUiTest
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import java.io.File
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking

/** The backups to restore from, from Settings as a person comes to them: the list was given no room at all there, and showed nothing. */
@OptIn(ExperimentalTestApi::class)
class RestoreListTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun over() = scope.cancel()

    @Test
    fun everyBackupIsThereToRestore() {
        for ((width, height) in listOf(1440 to 900, 411 to 850, 850 to 411)) runDesktopComposeUiTest(width, height) {
            val phone = minOf(width, height) < 600
            val h = TestHolders.make(scope)
            runBlocking { h.deps.deckRepository.save("restore-list", "Lanterns", Deck(main = List(40) { CardId(900_000_001) }), null) }
            // Two, and the older one with the deck that is gone by the second.
            val (had, before) = h.backups.list().size to h.backups.list().firstOrNull()?.file
            h.backups.backUpNow()
            waitUntil(timeoutMillis = 20_000) { h.backups.working == null && h.backups.list().firstOrNull()?.file.let { it != null && it != before } }
            val older = h.backups.list().first()
            runBlocking { h.deps.deckRepository.delete("restore-list") }
            assertTrue(had < 10, "the folder of the tests' process is not full of others")
            val host = SettingsHost("1.0.0", "", "", false, {}, {}, {}, {}, backups = h.backups)
            setContent {
                CompositionLocalProvider(LocalDensity provides Density(1f), LocalPhone provides phone) {
                    NuTheme(NuLook.LIGHT) { Box(Modifier.requiredSize(width.dp, height.dp)) { SettingsPage(h.builder, h.neue, host) } }
                }
            }
            fun press(words: String) {
                waitUntil(timeoutMillis = 10_000) { onAllNodesWithText(words, substring = true).fetchSemanticsNodes().isNotEmpty() }
                onAllNodesWithText(words, substring = true).onFirst().performClick()
                waitForIdle()
            }
            if (phone) press("Topics")
            press("Data & offline")
            press("Backups & restore")
            press("Restore")
            val all = h.backups.list()
            val rows = onAllNodes(hasText("decks · v", substring = true), useUnmergedTree = true).fetchSemanticsNodes().map { it.boundsInRoot }
            assertEquals(all.size, rows.size, "a row for each backup")
            assertTrue(rows.first().height > 8f && rows.first().bottom <= height, "the newest is in sight at $width wide: ${rows.first()}")
            // The page's own Restore, then a button a row, each beside its row and in sight for the first.
            val at = onAllNodesWithText("Restore", substring = true)
            val beside = at.fetchSemanticsNodes().withIndex().single { (_, n) -> n.boundsInRoot.let { b -> b.center.y in rows.first().run { top - 24f..bottom + 8f } && b.left >= rows.first().left + 40f } }
            assertTrue(beside.value.boundsInRoot.height > 8f && beside.value.boundsInRoot.right <= width)
            at[beside.index].performClick()
            waitUntil(timeoutMillis = 20_000) { h.backups.working == null && runBlocking { h.deps.deckRepository.byId("restore-list") } != null }
            assertEquals(older.manifest.at, h.backups.list().first { it.file == older.file }.manifest.at)
        }
    }

    /** Any dialog that stands in something that scrolls: it has its middle, and ends where the window does. */
    @Test
    fun aDialogInWhatScrollsHasItsMiddle() = runDesktopComposeUiTest(900, 700) {
        setContent {
            CompositionLocalProvider(LocalDensity provides Density(1f)) {
                NuTheme(NuLook.LIGHT) {
                    Column(Modifier.requiredSize(900.dp, 700.dp).verticalScroll(rememberScrollState())) {
                        NuDialog("A list", {}, description = "What it is.", footer = { Action("Cancel", {}) }) {
                            Column { repeat(60) { Words("Line $it", Modifier.height(20.dp)) } }
                        }
                    }
                }
            }
        }
        fun at(words: String) = onAllNodesWithText(words, useUnmergedTree = true).fetchSemanticsNodes().single().boundsInRoot
        assertTrue(at("What it is.").height > 8f && at("Line 0").height > 8f, "${at("What it is.")} ${at("Line 0")}")
        assertTrue(at("Line 20").height > 8f && at("Cancel").bottom <= 700f, "${at("Line 20")} ${at("Cancel")}")
    }

    /** What a row of Settings opens stands over the page: a dialog drawn in the row is in what scrolls. (QuickSettings is a dialog of the window's own.) */
    @Test
    fun noDialogOfSettingsIsDrawnInItsRow() {
        val opens = Regex("""\b\w*Dialog\(""")
        val function = Regex("""^\s{0,4}(?:(?:internal|private|suspend|inline) )*fun (?:[\w.<>]+\.)?(\w+)\(""")
        var over = 0
        val inRows = File("src/sharedMain/kotlin").walkTopDown().filter { it.name == "SettingsPage.kt" || (it.name.endsWith("Settings.kt") && it.name != "QuickSettings.kt") }.flatMap { file ->
            var of = ""
            val lines = file.readLines()
            lines.mapIndexedNotNull { n, line ->
                function.find(line)?.let { of = it.groupValues[1] }
                val said = line.trim()
                // A dialog's own function is drawn where it is called.
                if (!opens.containsMatchIn(line) || " fun " in " $said" || said.startsWith("import") || said.startsWith("*") || said.startsWith("/") || of.endsWith("Dialog")) return@mapIndexedNotNull null
                if ("OverSettings {" in line || "OverSettings {" in lines[n - 1]) { over++; null } else "${file.name}:${n + 1} $said"
            }
        }.toList()
        assertEquals(emptyList(), inRows, "draw it with OverSettings { … }")
        assertEquals(2, over, "Restore and the lab's Compare: the search still finds them")
    }
}
