package com.kaiharimoto.neue.world

import com.kaiharimoto.mastertool.core.world.RunRecord
import com.kaiharimoto.mastertool.core.world.World
import com.kaiharimoto.mastertool.core.world.WorldEvent
import com.kaiharimoto.mastertool.core.world.desk.WorldAddress
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.world.browser.pageTitle
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlin.test.Test
import kotlin.test.assertEquals

/** A run's tab is called by the run, also where a page it pinned was written down in the same millisecond, before it (B1268). */
class RunTabTest {
    @Test
    fun aRunsTabIsCalledByTheRunAndNeverByAPageItPinned() {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            val h = TestHolders.make(scope)
            val pinned = WorldEvent(5_000, WorldEvent.Kind.SHOW, WorldEvent.AI, board = "b1", text = "Pinned “How often”")
            val run = WorldEvent(5_000, WorldEvent.Kind.RUN, WorldEvent.AI, "sums.js", text = "Ran sums.js", run = RunRecord("js", "sums.js"))
            h.world.seed(World("runs", "Runs"), emptyMap(), emptyList(), listOf(pinned, run), null)
            assertEquals("sums.js", pageTitle(h, WorldAddress.Run(5_000)))
            assertEquals("A run", pageTitle(h, WorldAddress.Run(6_000)))
        } finally {
            scope.cancel()
        }
    }
}
