package com.kaiharimoto.neue.ai

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.width
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.commands
import com.kaiharimoto.neue.kit.MenuSpec
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.withTimeout
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

class AiDirectoryTest {
    private val sample = AiSession(
        "saved", title = "Opening hands", turns = listOf(
            ChatTurn.user("Which extender should I keep?", context = "hidden packet"),
            ChatTurn.assistant("Compare furniture ratios after siding."),
        ),
    )
    private val summaries = listOf(SessionSummary.of(sample))

    @Test
    fun blankSearchAndTitleMatchesUseOnlySummaries() = runBlocking {
        for (words in listOf("", "OPENING hands")) {
            val hits = findConversations(summaries, DirectoryQuery(words)) { error("Should not load a transcript") }
            assertEquals(listOf("saved"), hits.map { it.summary.id })
            assertNull(hits.single().excerpt)
        }
    }

    @Test
    fun locallyFindsBothSidesOfTheConversationAndExcludesHiddenContext() = runBlocking {
        for (words in listOf("extender", "RATIOS furniture")) {
            val hits = findConversations(summaries, DirectoryQuery(words)) { sample }
            assertTrue(hits.single().excerpt!!.contains(words.substringBefore(' '), ignoreCase = true))
        }
        assertTrue(findConversations(summaries, DirectoryQuery("hidden packet")) { sample }.isEmpty())
        assertTrue(findConversations(summaries, DirectoryQuery("not found")) { null }.isEmpty())
    }

    @Test
    fun guideOpensTheReaderWithoutAConnectionAndNotesKeepTheSameDeck() = runBlocking {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            val h = TestHolders.make(scope)
            val ai = h.ai
            ai.wizardOpen = false
            h.builder.newDeck()
            val guide = ai.directoryTools().single { it.title == "Read the deck guide" }
            for (query in listOf("player's guide", "player’s guide", "reader's guide", "reader’s guide")) {
                assertTrue(DirectoryQuery(query).matches(guide), query)
                assertTrue(h.commands(query).any { it.label == "Read this deck's guide" }, query)
            }
            guide.choose()
            assertNull(h.neue.reading)
            assertNull(ai.docOpen)
            val saved = CompletableDeferred<String>()
            h.builder.save(quiet = true) { saved.complete(it) }
            val id = withTimeout(5000L) { saved.await() }
            guide.choose()
            assertEquals(id, h.neue.reading)
            assertNull(ai.docOpen)
            h.neue.reading = null
            h.commands("guide").single { it.label == "Read this deck's guide" }.run()
            assertEquals(id, h.neue.reading)
            ai.openBook("other")
            ai.openGuideNotes("other", "Another deck")
            assertEquals(LivingDoc.Guide("other", "Another deck"), ai.docOpen)
            ai.docOpen = null
            assertEquals("other", h.neue.reading)
        } finally {
            scope.cancel()
        }
    }

    @Test
    fun directoryBackRestoresTheDraftSelectionAndToolAliasesOpenTheUsualActions() {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            val h = TestHolders.make(scope)
            val ai = h.ai
            val conn = AiConnection("directory-test", "anthropic", model = "scripted")
            h.neue.update(persist = false) { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
            ai.wizardOpen = false
            ai.composerField = TextFieldValue("Which group?", TextRange(2, 7))
            ai.openDirectory()
            ai.directory.query = "agents"
            val tool = ai.directoryTools().single(DirectoryQuery("agents")::matches)
            assertEquals("Start a Swarm", tool.title)
            tool.choose()
            assertTrue(ai.crewStartOpen)
            assertEquals("agents", ai.directory.query)
            ai.directory.previewId = sample.id
            ai.backFromDirectory()
            assertTrue(ai.historyOpen)
            assertNull(ai.directory.previewId)
            assertEquals("agents", ai.directory.query)
            ai.backFromDirectory()
            assertFalse(ai.historyOpen)
            assertEquals("Which group?", ai.draft)
            assertEquals(TextRange(2, 7), ai.composerField.selection)
            ai.openDirectory()
            assertEquals("", ai.directory.query)
            assertEquals(DirectoryScope.ALL, ai.directory.scope)
        } finally {
            scope.cancel()
        }
    }

    @Test
    fun holderBackClosesAnOverlayThenPreviewThenDirectoryBeforeTheBuilderLayer() {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            val h = TestHolders.make(scope)
            h.neue.form = FormFactor.DESK
            h.neue.update(persist = false) { it.copy(ai = it.ai.copy(enabled = true, panelOpen = true)) }
            h.neue.columnOut = true
            h.ai.draft = "Keep my question"
            h.ai.openDirectory()
            h.ai.directory.query = "hands"
            h.ai.directory.previewId = sample.id
            h.ai.moreBack = h.ai::backFromDirectory
            h.neue.menu = MenuSpec(Offset.Zero, emptyList())

            assertTrue(h.canGoBack())
            assertTrue(h.back())
            assertNull(h.neue.menu)
            assertEquals(sample.id, h.ai.directory.previewId)
            assertTrue(h.back())
            assertNull(h.ai.directory.previewId)
            assertTrue(h.ai.historyOpen)
            assertEquals("hands", h.ai.directory.query)
            assertTrue(h.back())
            assertFalse(h.ai.historyOpen)
            assertEquals("Keep my question", h.ai.draft)
            assertTrue(h.neue.columnOut)
            h.ai.moreBack = null
            assertTrue(h.back())
            assertFalse(h.neue.columnOut)
        } finally {
            scope.cancel()
        }
    }

    @OptIn(ExperimentalTestApi::class)
    /**
     * The window's effects are posted, as the app's are. Left to the harness, one runs in the middle of the frame that began
     * it, and the list asked to scroll there composes rows the same frame had not put in yet (one run in a few hundred).
     */
    @Test
    fun narrowHeaderFitsAndGroupEditsKeepTheDirectoryQuery() = runComposeUiTest(effectContext = StandardTestDispatcher()) {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            val h = TestHolders.make(scope)
            val conn = AiConnection("dock", "anthropic", model = "deepseek-flash")
            h.neue.update(persist = false) {
                it.copy(ai = it.ai.copy(enabled = true, panelOpen = true, connections = listOf(conn), active = conn.id))
            }
            h.ai.wizardOpen = false
            h.neue.showBuilderAiGroups(true)
            setContent {
                NuTheme(NuLook.LIGHT) {
                    Box(Modifier.width(344.dp)) {
                        AiPanel(h, edge = false, builderGroups = { Words("Group editor", it) })
                    }
                }
            }
            for (label in listOf("deepseek-flash…", "Chat", "Groups", "More...")) {
                val layout = mutableListOf<TextLayoutResult>()
                onNodeWithText(label, useUnmergedTree = true).performSemanticsAction(SemanticsActions.GetTextLayoutResult) { it(layout) }
                assertFalse(layout.single().isLineEllipsized(0), label)
            }
            onNodeWithText("More...").performClick()
            onNode(hasSetTextAction()).performTextReplacement("agents")
            onNodeWithText("Start a Swarm").assertExists()
            onNodeWithText("Groups").performClick()
            onNodeWithText("Group editor").assertExists()
            onNodeWithText("Chat").performClick()
            onNode(hasSetTextAction() and hasText("agents")).assertExists()
            onNode(hasText("Start a Swarm") and hasClickAction()).assertExists()
        } finally {
            scope.cancel()
        }
    }
}
