package com.kaiharimoto.neue.duel

import com.kaiharimoto.mastertool.core.duel.search.SearchVersions
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderCodec
import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout

/** The ladder's games and the search's versions, there and not to be read, are never taken for none and written over (B430). */
class HeldLadderTest {
    @Test
    fun aLadderThatCannotBeReadIsNotPlayedOver() = runBlocking {
        val nobodys = File("/proc/self/mem")
        if (!nobodys.exists()) return@runBlocking
        val dir = Files.createTempDirectory("ladder").toFile()
        val f = File(dir, LadderCodec.FILE)
        Files.createSymbolicLink(f.toPath(), nobodys.toPath())
        withContext(Dispatchers.Main) {
            val ladder = Ladders(dir)
            ladder.load()
            ladder.run()
            withTimeout(60_000) { while (ladder.problem == null) delay(20) }
            assertTrue("nothing was played" in assertNotNull(ladder.problem))
            assertTrue(ladder.book.games.isEmpty())
        }
        assertTrue(Files.isSymbolicLink(f.toPath()), "it is as it was")
    }

    @Test
    fun aProposedVersionNeverTakesTheNumberOfOneThatCannotBeRead() = runBlocking {
        val nobodys = File("/proc/self/mem")
        if (!nobodys.exists()) return@runBlocking
        val dir = Files.createTempDirectory("ladder").toFile()
        withContext(Dispatchers.Main) {
            val first = Ladders(dir).let { it.propose(it.inUse) }
            val f = File(File(dir, SearchVersions.FOLDER), SearchVersions.file(first.n))
            f.delete()
            Files.createSymbolicLink(f.toPath(), nobodys.toPath())
            val second = Ladders(dir).let { it.propose(it.inUse) }
            assertEquals(first.n + 1, second.n)
            assertTrue(Files.isSymbolicLink(f.toPath()), "it is as it was")
        }
    }
}
