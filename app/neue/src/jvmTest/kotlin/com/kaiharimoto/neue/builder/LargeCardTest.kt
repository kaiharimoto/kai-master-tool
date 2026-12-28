package com.kaiharimoto.neue.builder

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.platform.SoftwareKeyboardController
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.layout.Posture
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.Viewing
import com.kaiharimoto.neue.duel.DuelPage
import com.kaiharimoto.neue.kit.LocalHardwareKeyboard
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.Menu
import com.kaiharimoto.neue.kit.MenuEntry
import com.kaiharimoto.neue.shell.PhoneBar
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import com.kaiharimoto.neue.theme.NuType
import com.kaiharimoto.neue.theme.widthOf
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** A card opened large on a phone has no keyboard over it, and its name and figures whole; and no key is named where there are none. */
@OptIn(ExperimentalTestApi::class)
class LargeCardTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun over() = scope.cancel()

    private val lantern = Card(id = CardId(900000001), name = "Made-up Lanterns", type = "Effect Monster", frameType = "effect", description = "It does nothing.", atk = 1500, def = 1200, level = 4)

    private fun phone(size: Size, letters: Float, keys: Boolean = false, content: @Composable (NeueHolders) -> Unit, look: ComposeUiTest.(NeueHolders) -> Unit) =
        runSkikoComposeUiTest(size, Density(1f)) {
            val h = TestHolders.make(scope)
            h.neue.form = FormFactor.PHONE
            h.neue.posture = if (size.height > size.width) Posture.TALL else Posture.WIDE
            h.neue.touchOverride = true
            setContent {
                CompositionLocalProvider(LocalDensity provides Density(1f, letters), LocalPhone provides true, LocalTouchFirst provides true, LocalHardwareKeyboard provides keys) {
                    NuTheme(NuLook.LIGHT) { Box(Modifier.fillMaxSize()) { content(h) } }
                }
            }
            waitForIdle()
            look(h)
        }

    private fun ComposeUiTest.said(): List<String> = onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsProperties.Text), useUnmergedTree = true)
        .fetchSemanticsNodes().flatMap { n -> n.config[SemanticsProperties.Text].map { it.text } }

    /** B1275. */
    @Test
    fun theSoftKeyboardIsAwayWhileACardCoversTheSearch() {
        val did = mutableListOf<String>()
        val keyboard = object : SoftwareKeyboardController {
            override fun show() { did += "shown" }
            override fun hide() { did += "hidden" }
        }
        phone(Size(360f, 800f), 1f, content = { h ->
            CompositionLocalProvider(LocalSoftwareKeyboardController provides keyboard) { CardViewer(h.builder, h.neue) }
        }) { h ->
            for (searching in listOf(true, false)) {
                did.clear()
                runOnIdle { h.neue.searchFocused = searching; h.neue.viewing = Viewing(lantern, null, 0) }
                waitForIdle()
                assertEquals(listOf("hidden"), did.toList())
                runOnIdle { h.neue.viewing = null }
                waitForIdle()
                assertEquals(if (searching) listOf("hidden", "shown") else listOf("hidden"), did.toList())
            }
        }
    }

    /** B1276. */
    @Test
    fun aCardsNameAndFiguresAreWholeAtTwiceTheLetters() {
        for (size in listOf(Size(360f, 800f), Size(800f, 360f))) for (letters in listOf(1f, 2f)) phone(size, letters, content = { CardViewer(it.builder, it.neue) }) { h ->
            runOnIdle { h.neue.viewing = Viewing(lantern, null, 0) }
            waitForIdle()
            for (words in listOf(lantern.name, "ATK", "DEF", "1500", "1200", "Level")) {
                val node = onAllNodes(SemanticsMatcher(words) { n -> n.config.getOrNull(SemanticsProperties.Text)?.any { it.text == words } == true }, useUnmergedTree = true)
                    .fetchSemanticsNodes().first()
                val laid = mutableListOf<TextLayoutResult>()
                node.config[SemanticsActions.GetTextLayoutResult].action!!(laid)
                val text = laid.single()
                val room = text.layoutInput.constraints.maxWidth
                assertTrue(words == lantern.name || text.multiParagraph.maxIntrinsicWidth <= room, "$words has $room of ${text.multiParagraph.maxIntrinsicWidth} at $size, letters $letters")
                for (line in 0 until text.lineCount - 1) {
                    val end = text.getLineEnd(line)
                    assertTrue(words[end - 1] in " -", "$words breaks after “${words.take(end)}” at $size, letters $letters")
                }
            }
        }
    }

    /** B1277. */
    @Test
    fun aPhoneWithNoKeyboardIsToldOfNoKey() {
        for (keys in listOf(false, true)) {
            val rows = listOf(MenuEntry("Solve", hint = "Alt S") {}, MenuEntry("The card", hint = "Read it large") {}, MenuEntry("Sit", hint = "Tab") {})
            phone(Size(360f, 800f), 1f, keys, content = { Menu(rows, {}) }) {
                assertEquals(listOf(keys, true, keys), listOf("Alt S", "Read it large", "Tab").map { it in said() })
            }
            phone(Size(360f, 800f), 1f, keys, content = { DuelPage(it) }) { h ->
                runOnIdle { h.duel.setupOpen = true }
                waitForIdle()
                assertEquals(keys to !keys, said().any { "Tab sits you" in it } to said().any { "Sit at the other seat" in it })
            }
        }
    }

    /**
     * A tap where the deck's name had stood opened its guide: the name kept no room beside it. Three letters of it and the dots are
     * read beside the guide, however large the letters are, or the guide is not there.
     */
    @Test
    fun theDecksNameKeepsItsRoomInTheBarBeforeItsGuide() {
        val seen = mutableSetOf<Boolean>()
        for (wide in listOf(320f, 360f, 412f)) for (letters in listOf(1f, 1.3f, 1.6f, 2f)) for (update in listOf(null, "9.9.9")) phone(Size(wide, 800f), letters, content = { h ->
            PhoneBar(h.neue, h.builder, update, {}, {}, { emptyList() }, ai = { Box(Modifier.size(36.dp)) })
            least = NuType.widthOf("Unt…", NuType.textMedium(LocalNuFonts.current)).value
        }) {
            val guide = "Guide" in said()
            val name = onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsProperties.EditableText), useUnmergedTree = true).fetchSemanticsNodes().single()
            seen += guide
            assertTrue(if (guide) name.size.width >= least - 1f else letters > 1f, "$wide dp, letters $letters, $update: ${name.size.width} of $least, the guide $guide")
        }
        assertEquals(setOf(true, false), seen)
    }

    private var least = 0f
}
