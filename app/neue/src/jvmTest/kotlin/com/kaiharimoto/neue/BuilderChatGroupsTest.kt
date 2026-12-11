package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.layout.PaneBudget
import com.kaiharimoto.mastertool.core.layout.PoolStop
import com.kaiharimoto.mastertool.core.layout.Posture
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.builder.showColumn
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class BuilderChatGroupsTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun finish() = scope.cancel()

    private fun openPanel(form: FormFactor): NeueHolders = TestHolders.make(scope).also { h ->
        val connection = AiConnection("test", "anthropic", model = "offline")
        h.neue.form = form
        h.neue.update(persist = false) {
            it.copy(ai = it.ai.copy(enabled = true, panelOpen = true, active = connection.id, connections = listOf(connection)))
        }
    }

    @Test
    fun phoneEditsOnTheDeckAndReturnsToTheSameChat() {
        val h = openPanel(FormFactor.PHONE)
        h.neue.posture = Posture.TALL
        h.neue.update(persist = false) { it.copy(phoneDockStop = PoolStop.PEEK.name) }
        h.ai.draft = "Keep this while editing groups"
        assertTrue(h.neue.aiSheet)

        h.neue.showBuilderAiGroups(true)
        assertTrue(h.neue.phoneAiGroups)
        assertFalse(h.neue.aiSheet)
        assertEquals(PoolStop.HALF.name, h.neue.prefs.phoneDockStop)
        h.builder.startGroupDraft()
        assertTrue(h.back())
        assertTrue(h.neue.phoneAiGroups)
        assertTrue(h.builder.groupDraft == null)
        assertTrue(h.back())
        assertTrue(h.neue.aiSheet)
        assertEquals("Keep this while editing groups", h.ai.draft)
    }

    @Test
    fun aNarrowChatLayerCanReopenWhileTheInspectorIsHidden() {
        val h = openPanel(FormFactor.DESK)
        val neue = h.neue
        neue.update(persist = false) { it.copy(inspectorVisible = false) }
        neue.builderPanes = PaneBudget.solve(820, 700, false, false, true, false, true)
        assertTrue(neue.builderPanes!!.columnLayer)

        showColumn(neue)
        assertTrue(neue.columnOut)
        assertFalse(neue.prefs.inspectorVisible)
        h.run(DeskAction.TOGGLE_INSPECTOR)
        assertFalse(neue.columnOut)
        assertFalse(neue.aiPanelVisible)
        h.ai.toggle()
        assertTrue(neue.aiPanelVisible)
        h.run(DeskAction.TOGGLE_INSPECTOR)
        // A group edited from the deck while the layer is tucked away reveals its controls.
        neue.showBuilderAiGroups(true)
        assertTrue(neue.columnOut)
        assertTrue(neue.aiDocked)
        neue.update(persist = false) { it.copy(ai = it.ai.copy(panelOpen = false)) }
        assertFalse(neue.builderAiGroups)
        assertFalse(neue.columnOut)
    }
}
