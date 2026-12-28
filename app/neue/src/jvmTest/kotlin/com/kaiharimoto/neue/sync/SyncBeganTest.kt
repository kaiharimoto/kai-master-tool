package com.kaiharimoto.neue.sync

import com.kaiharimoto.mastertool.core.sync.Sync
import com.kaiharimoto.mastertool.core.sync.SyncState
import com.kaiharimoto.mastertool.core.sync.Taken
import com.kaiharimoto.mastertool.core.sync.Version
import com.kaiharimoto.mastertool.core.sync.Was
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals

/** B1285: the app's own start looks at what it was about to delete as it ended, whether or not anything syncs. */
class SyncBeganTest {
    @Test
    fun asTheAppOpensWhatWasDeletedIsSaid() = runBlocking {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        val dir = File(Platform.dataDir, "sync")
        val before = dir.takeIf { it.isDirectory }?.walkTopDown()?.filter { it.isFile }?.associateWith { it.readBytes() }.orEmpty()
        val still = File(Platform.dataDir, "effects/900000777.js")
        try {
            dir.mkdirs()
            still.apply { parentFile.mkdirs() }.writeText("// made up")
            val h = TestHolders.make(scope)
            h.deps.preferencesRepository.syncMark("made-up")
            val paths = listOf("webs/gone.json", "decks/gone.json", "effects/900000778.js", "effects/900000777.js")
            fun text(taken: Taken) = "\n" + Sync.json.encodeToString(Taken.serializer(), taken) + "\n"
            File(dir, "state.json").writeText(Sync.json.encodeToString(SyncState.serializer(), SyncState("d", paths.associateWith { Version("a", 1, "d") }, 5)))
            val goes = Version("", 9, "phone", deleted = true)
            val lines = paths.joinToString("") { text(Taken("made-up", mapOf(it to goes), 5, mapOf(it to Was("a", 1)))) }
            File(dir, "taken.jsonl").writeText(lines)
            h.sync.began.join()
            val said = File(dir, "taken.jsonl").readText().removePrefix(lines)
            assertEquals(Taken("made-up", (paths - "effects/900000777.js").associateWith { goes }, 5), Sync.json.decodeFromString(Taken.serializer(), said))
        } finally {
            scope.cancel()
            still.delete()
            dir.listFiles().orEmpty().filter { it.isFile && it !in before }.forEach { it.delete() }
            before.forEach { (file, bytes) -> file.writeBytes(bytes) }
        }
    }
}
