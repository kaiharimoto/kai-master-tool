package com.kaiharimoto.neue

import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.test.swipe
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.height
import androidx.compose.ui.unit.width
import com.kaiharimoto.mastertool.core.layout.Posture
import com.kaiharimoto.neue.ai.MemoryDialog
import com.kaiharimoto.neue.ai.course.ReplayLibraryDialog
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import java.io.File
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/** The dialogs of several parts on a phone held either way, at the letters' own size and a third larger (B1109, B1110). */
@OptIn(ExperimentalTestApi::class, ExperimentalCoroutinesApi::class)
class PhoneDialogsTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    private companion object {
        val PHONES = listOf(800 to 360, 360 to 740)
        val TABLETS = listOf(1280 to 800, 800 to 1280, 600 to 960)
    }

    @AfterTest
    fun finish() = scope.cancel()

    private fun onPhones(content: @Composable (NeueHolders) -> Unit, files: Map<String, String>, sizes: List<Pair<Int, Int>> = PHONES, look: ComposeUiTest.(String) -> Unit) {
        for ((wide, tall) in sizes) for (letters in listOf(1f, 1.3f)) {
            val h = TestHolders.make(scope)
            h.neue.posture = if (wide > tall) Posture.WIDE else Posture.TALL
            files.forEach { (path, text) -> h.ai.files.write(path, text) }
            // What a page reads aside comes back to the window's own thread, as in the app: as the tests have it, it is set from the
            // thread it was read on, and one set in the middle of a drawing is never drawn.
            runSkikoComposeUiTest(Size(wide.toFloat(), tall.toFloat()), Density(1f), effectContext = StandardTestDispatcher()) {
                setContent {
                    NuTheme(NuLook.LIGHT) {
                        CompositionLocalProvider(LocalPhone provides (sizes == PHONES), LocalDensity provides Density(1f, letters)) { content(h) }
                    }
                }
                look("$wide by $tall at $letters")
            }
        }
    }

    /** [words] can be brought into sight, all its words' width and most of its height. */
    private fun ComposeUiTest.reached(words: String, where: String) {
        waitUntil(timeoutMillis = 20_000) { onAllNodesWithText(words).fetchSemanticsNodes().isNotEmpty() }
        onNodeWithText(words).performScrollTo()
        waitForIdle()
        // A dialog says its list's scroll as its own, so what the list still cuts counts as in sight: a finger brings the rest up.
        if (onNodeWithText(words).getBoundsInRoot().height < onNodeWithText(words).getUnclippedBoundsInRoot().height) {
            onNodeWithText(words).performTouchInput { swipe(Offset(centerX, 2f), Offset(centerX, -48f)) }
            waitForIdle()
        }
        val seen = onNodeWithText(words).getBoundsInRoot()
        val whole = onNodeWithText(words).getUnclippedBoundsInRoot()
        assertTrue(seen.height >= whole.height * 0.8f && seen.height >= 14.dp && seen.width >= whole.width - 9.dp, "$words, $where: $seen of $whole")
    }

    @Test
    fun aReplayIsReadAndPlayedOnAPhone() {
        nothingLeftIn("ai/courses", "ai/replays")
        val shot = Json.parseToJsonElement(File("../../fixtures/ui/ai/replays.talk.json").readText()).jsonObject
        val files = shot.getValue("files").jsonObject.mapValues { it.value.jsonPrimitive.content }.mapKeys { it.key.removePrefix("ai/") }
        onPhones({ h -> h.ai.replays.open = true; ReplayLibraryDialog(h.ai) { _, _ -> } }, files) { where ->
            waitUntil(timeoutMillis = 20_000) { onAllNodesWithText("Robin vs Noor").fetchSemanticsNodes().isNotEmpty() }
            onNodeWithText("Robin vs Noor").performScrollTo().performClick()
            for (words in listOf("Game 2", "Open on DuelingBook", "Close")) reached(words, where)
        }
    }

    @Test
    fun whatSleepOffersIsReachedOnAPhoneAndATablet() {
        val book = """{"deckId":"d1","entries":[{"id":"l1","kind":"LINE","title":"Line 1"}]}"""
        onPhones({ h -> h.ai.memoryOpen = "brain/d1"; MemoryDialog(h.ai) }, mapOf("playbooks/d1.json" to book)) { where ->
            for (words in listOf("Sleep", "Sleep with Ai", "Deep", "Close")) reached(words, where)
        }
        onPhones({ h -> h.ai.memoryOpen = "brain/d1"; MemoryDialog(h.ai) }, mapOf("playbooks/d1.json" to book), TABLETS) { where ->
            for (words in listOf("Sleep", "Sleep with Ai", "Deep", "Close")) reached(words, where)
        }
    }

    @Test
    fun aChoiceThatWrapsKeepsEachOfItsWordsWhole() = runSkikoComposeUiTest(Size(360f, 740f), Density(1f)) {
        val places = listOf("On this screen", "Host on the network", "Join a table", "The Lounge")
        setContent {
            NuTheme(NuLook.LIGHT) {
                CompositionLocalProvider(LocalDensity provides Density(1f, 1.3f)) {
                    Choice.row(places[0], places, { it }, {}, Modifier.width(328.dp), wraps = true)
                }
            }
        }
        for (words in places) {
            val at = onNodeWithText(words).getBoundsInRoot()
            assertTrue(at.width >= 60.dp && at.right <= 328.dp && at.height >= 14.dp, "$words: $at")
        }
    }

    /** With Android's largest letters every choice wraps, asked to or not (B1119); at their own size none does. */
    @Test
    fun withTheLargestLettersEveryChoiceWraps() {
        for ((letters, lines) in listOf(1f to 1, 2f to 2)) runSkikoComposeUiTest(Size(360f, 740f), Density(1f)) {
            val views = listOf("The field", "The event", "Matchups")
            setContent {
                NuTheme(NuLook.LIGHT) {
                    CompositionLocalProvider(LocalDensity provides Density(1f, letters)) { Choice.row(views[0], views, { it }, {}, Modifier.width(300.dp)) }
                }
            }
            val at = views.map { onNodeWithText(it).getBoundsInRoot() }
            assertTrue(at.map { it.top }.distinct().size == lines && at.all { it.right <= 300.dp && it.width >= 40.dp }, "$letters: $at")
        }
    }
}
