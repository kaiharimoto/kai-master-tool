package com.kaiharimoto.neue.duel

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.runDesktopComposeUiTest
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.effects.FxSamples
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.layout.DuelLayouter
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.kit.LocalHardwareKeyboard
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel

/** What stands beside the duel's table and over its foot. */
@OptIn(ExperimentalTestApi::class)
class DuelRailsTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun over() = scope.cancel()

    private fun dealt(id: String, lines: Int): NeueHolders = TestHolders.make(scope).also { deal(it, id, lines) }

    private fun deal(h: NeueHolders, id: String, lines: Int) {
        h.duel.start(DuelHeader(id, 3, List(2) { SeatSetup("Seat ${it + 1}", List(40) { 900_000_001 }) }))
        repeat(lines) { check(h.duel.act(listOf(DuelAction.Chat(0, "$id line $it")), 0)) }
    }

    private fun ComposeUiTest.shows(h: NeueHolders, keyboard: Boolean = true, on: () -> Boolean = { true }) = setContent {
        CompositionLocalProvider(LocalDensity provides Density(1f), LocalHardwareKeyboard provides keyboard) {
            NuTheme(NuLook.LIGHT) {
                Box(Modifier.requiredSize(1600.dp, 900.dp)) {
                    h.duel.game?.takeIf { on() }?.let { DuelPlayArea(NeueTableHost(h), h.duel, it, FormFactor.DESK, phone = false) }
                }
            }
        }
    }

    private fun ComposeUiTest.count(words: String) = onAllNodesWithText(words, substring = true, useUnmergedTree = true).fetchSemanticsNodes().size

    /** B121: a log opened part way through a duel stands at its last line, and so does another duel's put in its place. */
    @Test
    fun aLogOpenedPartWayStandsAtItsEnd() = runDesktopComposeUiTest(1600, 900) {
        val h = dealt("one", 60)
        var on by mutableStateOf(true)
        shows(h) { on }
        waitForIdle()
        assertEquals(1, count("one line 59"))
        assertEquals(0, count("one line 0"))
        on = false
        waitForIdle()
        on = true
        waitForIdle()
        assertEquals(1, count("one line 59"), "opened again")
        runOnIdle { deal(h, "two", 80) }
        waitForIdle()
        assertEquals(1, count("two line 79"), "another duel's")
    }

    /** B123: where there is no key to press, nothing says what keys do. */
    @Test
    fun theKeysAreListedOnlyWhereThereAreKeys() {
        for (keyboard in listOf(true, false)) runDesktopComposeUiTest(1600, 900) {
            shows(dealt("keys", 0), keyboard)
            waitForIdle()
            assertEquals(if (keyboard) 1 else 0, count("Walk the table"))
            assertEquals(keyboard, count("Hide") > 0)
        }
    }

    /** B124: the word under a card pointed at in the near hand is in the window. */
    @Test
    fun aWordUnderTheNearHandIsInSight() = runDesktopComposeUiTest(1600, 900) {
        val h = dealt("ping", 0)
        shows(h)
        waitForIdle()
        runOnIdle { h.duel.act(listOf(DuelAction.Ping(0, uid = h.duel.game!!.state.seats[0].hand.first())), 0) }
        waitForIdle()
        val word = onAllNodesWithText("Look", useUnmergedTree = true).fetchSemanticsNodes().first().boundsInRoot
        val whole = onAllNodesWithText("Look", useUnmergedTree = true).fetchSemanticsNodes().first().size.height
        assertTrue(word.bottom <= 900f && word.height >= whole - 1f && whole > 10, "$word of $whole")
    }

    /**
     * B998: on the smallest phone lying down, with one player's table and its largest letters, a Shortcut's question stands
     * beside the table and its buttons are whole in sight.
     */
    @Test
    fun aQuestionsButtonsAreInSightAtAnySizeOfLetters() {
        for (letters in listOf(1f, 1.3f, 2f, 2.6f)) for ((solo, typed) in listOf(true to false, false to false, true to true)) runDesktopComposeUiTest(584, 220) {
            val h = TestHolders.make(scope)
            val d = h.duel
            d.catalog = FxSamples.catalog
            d.writtenEffects = { FxSamples.written() }
            d.game = FxSamples.game(solo = solo)
            check(d.useShortcut(if (typed) FxSamples.U.OATH else FxSamples.U.HERALD)) { "${d.problem}" }
            // A name to declare: its field is on the line of the way back.
            if (typed) check(d.shortcutPart.key(DeskAction.SHORTCUT_S3)) { "${d.shortcutPart.question}" }
            setContent {
                CompositionLocalProvider(LocalDensity provides Density(1f, letters), LocalPhone provides true) {
                    NuTheme(NuLook.LIGHT) {
                        Box(Modifier.requiredSize(584.dp, 220.dp)) {
                            d.game?.let { DuelPlayArea(NeueTableHost(h), d, it, FormFactor.PHONE, phone = true) }
                        }
                    }
                }
            }
            waitForIdle()
            val said = "letters $letters, solo $solo, typed $typed"
            val window = assertNotNull(d.shortcutPart.windowAt, said)
            val field = DuelLayouter.solve(584f, 220f, !solo, FormFactor.PHONE, column = true).field
            assertTrue(window.right <= field.left && window.bottom <= 220f, "$said: $window over $field")
            val button = onAllNodesWithText(if (typed) "Back" else "Cancel").fetchSemanticsNodes().single()
            val back = button.boundsInRoot
            assertTrue(back.height >= 23f && back.height >= button.size.height && back.bottom <= window.bottom && back.right <= window.right, "$said: $back in $window")
            if (typed) {
                val field = onAllNodes(hasSetTextAction()).fetchSemanticsNodes().map { it.boundsInRoot }.single { it.top < back.bottom && it.bottom > back.top }
                assertTrue(field.left >= back.right && field.right <= window.right && field.bottom <= window.bottom, "$said: $field beside $back")
            }
        }
    }
}
