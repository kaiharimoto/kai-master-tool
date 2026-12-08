package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.operator.OperatorLock
import com.kaiharimoto.mastertool.core.sync.SyncedPrefs
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.run
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * The second review's L8 on the app's real holders: every action the target lock lets through as a look ([OperatorLock.LOOKS])
 * is run, and nothing stored changes — the synced settings, the deck in the builder, and the files kept under `ai/`, `world/`,
 * `present/` and `duel/`. A look that writes leaves the list.
 */
class OperatorLooksTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    private fun stored(h: NeueHolders): String = buildString {
        append(SyncedPrefs.extract(h.neue.prefs).decodeToString()).append('\n')
        append(h.builder.deckId).append(' ').append(h.builder.deck).append('\n')
        listOf("ai", "world", "present", "duel").map { File(Platform.dataDir, it) }.filter { it.isDirectory }.forEach { root ->
            root.walkTopDown().filter { it.isFile && "traces" !in it.path }.sortedBy { it.path }.forEach { f ->
                append(f.relativeTo(Platform.dataDir).path).append(' ').append(f.length()).append(' ').append(f.lastModified()).append('\n')
            }
        }
    }

    @Test
    fun everyLookChangesNothingStored() = runBlocking {
        val h = TestHolders.make(scope)
        OperatorLock.LOOKS.forEach { action ->
            withContext(Dispatchers.Main) { h.neue.flush() }
            val before = stored(h)
            withContext(Dispatchers.Main) { runCatching { h.run(action) } }
            delay(50)
            withContext(Dispatchers.Main) { h.neue.flush() }
            assertEquals(before, stored(h), "$action changed what is stored")
        }
        // And what the review found writing is no look.
        listOf(DeskAction.SHOW_LIST, DeskAction.TOGGLE_KEYS, DeskAction.WORLD_NEXT_WINDOW, DeskAction.WORLD_PREVIOUS_WINDOW)
            .forEach { assertTrue(OperatorLock.actionChanges(it), "$it") }
    }
}
