package com.kaiharimoto.neue

import com.kaiharimoto.neue.sync.SeenTimes
import com.kaiharimoto.neue.sync.NeueSyncLocal
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.platform.UnreadDocuments
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.present.PresentCodec
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.shootout.model.Answer
import com.kaiharimoto.mastertool.core.shootout.select.Proposal
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutCodec
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutPaths
import com.kaiharimoto.mastertool.core.shootout.store.TrialNote
import com.kaiharimoto.neue.duel.Duels
import com.kaiharimoto.neue.duel.flushNow
import com.kaiharimoto.neue.present.Presentations
import com.kaiharimoto.neue.shootout.ShootoutVersus
import com.kaiharimoto.neue.shootout.Shootouts
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Runnable
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import java.io.File
import java.nio.file.Files
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.coroutines.CoroutineContext
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * A store of the person's that is there and does not read, damaged or a newer version's, is never taken for an empty one and
 * written over: it stays as it is to the byte, and its page says so (B102, B431). The duel left in play is set aside, as whole.
 */
class UnreadStoresTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val root = Files.createTempDirectory("stores").toFile()

    private val folder = UnreadDocuments.folder

    @BeforeTest
    fun here() {
        UnreadDocuments.folder = { File(root, "backups/unread") }
    }

    @AfterTest
    fun away() {
        UnreadDocuments.folder = folder
        scope.cancel()
        root.deleteRecursively()
    }

    /** What a file may hold that this version makes nothing of: cut off, another thing, a newer version's. */
    private fun unread(whole: String) = listOf(whole.dropLast(whole.length / 2), "[]", """{"newer":{"than":"this"}}""")

    /** A file any user may see and nobody can read, root too; none on a system without it. */
    private val nobodys = File("/proc/self/mem").takeIf { it.isFile && runCatching { it.readText() }.isFailure }

    private suspend fun until(what: String, done: () -> Boolean) {
        val until = System.currentTimeMillis() + 20_000
        while (!withContext(Dispatchers.Main) { done() }) {
            check(System.currentTimeMillis() < until) { "never $what" }
            delay(5)
        }
    }

    private suspend fun <T> onPage(does: () -> T): T = withContext(Dispatchers.Main) { does() }

    // ---- Shootout -----------------------------------------------------------------------------------------------------------

    private suspend fun shootout(): Pair<NeueHolders, Shootouts> {
        val h = TestHolders.make(scope)
        val main = listOf(14558127, 27204311, 10045474, 12580477).flatMap { id -> List(10) { CardId(id) } }
        h.deps.deckRepository.save(DECK, "Made up", Deck(main))
        return h to Shootouts(root, h)
    }

    private suspend fun Shootouts.read() {
        onPage { prepare(DECK, null) }
        until("read") { !loading }
    }

    /** A session begun if it can be, and one hand answered. */
    private suspend fun Shootouts.judge() {
        onPage { start() }
        until("dealt") { !thinking }
        val before = log?.trials?.size
        if (!running) return
        onPage { if (proposal is Proposal.Rate) answer(Answer.LEAN_WIN) else prefer(true) }
        until("answered") { !thinking && log?.trials?.size != before }
    }

    @Test
    fun judgedHandsThatDoNotReadAreLeftAsTheyAre() = runBlocking {
        val (_, s) = shootout()
        val file = File(root, ShootoutPaths.file(DECK, null))
        // The first of all: there is no file, and one is made.
        s.read()
        assertNull(s.problem)
        s.judge()
        until("kept") { file.isFile }
        val whole = file.readText()
        assertEquals(1, assertNotNull(ShootoutCodec.decode(whole)).trials.size)
        for (text in unread(whole)) {
            file.writeText(text)
            s.read()
            s.judge()
            onPage { s.addNote(TrialNote("n", "A note", 1L)) }
            delay(100)
            assertEquals(text, file.readText(), "written over")
            assertTrue("cannot read" in s.problem.orEmpty() && "It is left as it is" in s.problem.orEmpty(), "${s.problem}")
            assertNull(s.log, "and none of another deck's hands stand in for them")
        }
        // Put back, it is read, and added to.
        file.writeText(whole)
        onPage { s.reload() }
        until("read again") { !s.loading && s.problem == null }
        s.judge()
        until("kept") { ShootoutCodec.decode(file.readText())?.trials?.size == 2 }
        assertEquals(ShootoutCodec.decode(whole)!!.trials.single(), ShootoutCodec.decode(file.readText())!!.trials.first())
    }

    @Test
    fun judgedHandsAnotherProgramHoldsAreNotLost() = runBlocking {
        val held = nobodys ?: return@runBlocking
        val (_, s) = shootout()
        val file = File(root, ShootoutPaths.file(DECK, null))
        s.read()
        s.judge()
        until("kept") { file.isFile }
        val whole = file.readText()
        file.delete()
        Files.createSymbolicLink(file.toPath(), held.toPath())
        s.read()
        s.judge()
        assertTrue(Files.isSymbolicLink(file.toPath()), "written over")
        assertTrue("could not be read just now" in s.problem.orEmpty(), "${s.problem}")
        file.delete()
        file.writeText(whole)
        onPage { s.reload() }
        until("read again") { !s.loading }
        assertNull(s.problem)
        assertEquals(1, s.log?.trials?.size)
    }

    @Test
    fun aComparisonThatDoesNotReadIsLeftAsItIs() = runBlocking {
        val (h, s) = shootout()
        s.read()
        onPage {
            s.versus.chooseCard(14558127)
            s.versus.chooseSubstitute(23434538)
        }
        val file = File(root, ShootoutPaths.versus(DECK, null, 14558127, 23434538))
        for (text in unread("""{"deck":"$DECK","versus":{"card":14558127,"substitute":23434538},"trials":[]}""")) {
            file.parentFile.mkdirs()
            file.writeText(text)
            h.neue.note = null
            onPage { s.versus.begin() }
            until("begun or not") { !s.versus.thinking }
            assertEquals(ShootoutVersus.Phase.SETUP, s.versus.phase)
            assertTrue("cannot read" in h.neue.note?.message.orEmpty(), "${h.neue.note?.message}")
            assertEquals(text, file.readText())
        }
    }

    // ---- Present ------------------------------------------------------------------------------------------------------------

    private suspend fun Presentations.renamed(to: String) = onPage { rename(to); flushNow() }

    @Test
    fun aPresentationThatDoesNotReadIsLeftAsItIs() = runBlocking {
        val said = CopyOnWriteArrayList<String>()
        val dir = File(root, "present")
        val file = File(dir, "p-made-up.json")
        // The first of all: there is no folder, and it is made.
        val first = Presentations(dir, onFailure = { said += it })
        onPage { first.create(Presentation(id = "p-made-up", name = "Made up")) }
        first.renamed("Written")
        assertEquals("Written", PresentCodec.decode(file.readText())?.name)
        assertEquals(emptyList(), said)
        val whole = file.readText()
        for (text in unread(whole)) {
            // Under the editor, as a sync or a restore puts one there; and one that was there before the app was opened.
            file.writeText(text)
            first.renamed("Over it ${text.length}")
            assertEquals(text, file.readText(), "written over")
            assertTrue("cannot read" in first.saveProblem.orEmpty(), "${first.saveProblem}")
            val heard = CopyOnWriteArrayList<String>()
            val again = Presentations(dir, onFailure = { heard += it })
            again.ensureLoaded()
            assertEquals(emptyList(), again.library)
            until("said") { heard.isNotEmpty() }
            assertTrue("p-made-up.json" in heard.single(), "$heard")
            onPage { again.create(Presentation(id = "p-made-up", name = "Of the same id")) }
            again.renamed("Over it too")
            assertEquals(text, file.readText(), "written over")
        }
        // Put back, the editor's own last edit goes in.
        file.writeText(whole)
        first.renamed("At last")
        assertNull(first.saveProblem)
        assertEquals("At last", PresentCodec.decode(file.readText())?.name)
    }

    @Test
    fun aPresentationHeldForAMomentIsSavedAsBefore() = runBlocking {
        val held = nobodys ?: return@runBlocking
        val dir = File(root, "present")
        val file = File(dir, "p-made-up.json")
        val present = Presentations(dir)
        onPage { present.create(Presentation(id = "p-made-up", name = "Made up")) }
        present.renamed("Written")
        val out = { file.delete(); Files.createSymbolicLink(file.toPath(), held.toPath()) }
        // What this editor wrote or read is its own to write again, whoever holds it.
        out()
        present.renamed("While held")
        assertNull(present.saveProblem)
        assertEquals("While held", PresentCodec.decode(file.readText())?.name)
        // One nobody has read is not.
        out()
        val other = Presentations(dir)
        onPage { other.create(Presentation(id = "p-made-up", name = "Of the same id")) }
        other.renamed("Over it")
        assertTrue(Files.isSymbolicLink(file.toPath()), "written over")
        assertTrue("could not be read just now" in other.saveProblem.orEmpty(), "${other.saveProblem}")
    }

    /** A change whose save failed is tried again once another is edited, and is in the list meanwhile (B649). */
    @Test
    fun aChangeThatCouldNotBeSavedIsNotGivenUp() = runBlocking {
        val dir = File(root, "present")
        val present = Presentations(dir)
        onPage { present.create(Presentation(id = "p-first", name = "First")) }
        present.renamed("Written")
        val file = File(dir, "p-first.json")
        val whole = file.readText()
        file.writeText("{ not this version's")
        present.renamed("Not saved")
        onPage { present.create(Presentation(id = "p-second", name = "Second")) }
        present.renamed("Of its own")
        assertEquals("Of its own", PresentCodec.decode(File(dir, "p-second.json").readText())?.name)
        assertTrue(present.saving && present.saveProblem != null, "still said")
        onPage { present.reload() }
        delay(300)
        assertEquals(setOf("Not saved", "Of its own"), present.library.map { it.name }.toSet())
        file.writeText(whole)
        present.renamed("Again")
        assertEquals("Not saved", PresentCodec.decode(file.readText())?.name)
        assertTrue(!present.saving && present.saveProblem == null)
    }

    /** One saved while the folder is read is in the list as it was saved, not as the reading saw it (B649), and one from elsewhere that is newer stands. */
    @Test
    fun aPresentationSavedWhileTheFolderIsReadIsTheNewer() = runBlocking {
        val dir = File(root, "present")
        val held = CopyOnWriteArrayList<Runnable>()
        val present = Presentations(dir, reading = object : CoroutineDispatcher() {
            override fun dispatch(context: CoroutineContext, block: Runnable) { held += block }
        })
        onPage { present.create(Presentation(id = "p-first", name = "First")) }
        present.renamed("Read")
        onPage { present.reload() }
        until("asked for") { held.size == 1 }
        // The reading is over, and what it saw comes to the page behind what is done there now.
        onPage {
            held.single().run()
            present.rename("Saved since")
            present.create(Presentation(id = "p-second", name = "Second"))
            present.rename("Made since")
            present.flushNow()
            assertTrue(!present.saving)
        }
        onPage { }
        assertEquals(setOf("Saved since", "Made since"), onPage { present.library.map { it.name }.toSet() })
        // From another device, later than the one written here.
        held.clear()
        onPage { present.reload() }
        until("asked for") { held.size == 1 }
        val file = File(dir, "p-second.json")
        file.writeText(PresentCodec.encode(present.library.first { it.id == "p-second" }.copy(name = "From elsewhere", updatedAt = Long.MAX_VALUE / 2)))
        onPage {
            held.single().run()
            present.rename("Here")
            present.flushNow()
        }
        onPage { }
        assertEquals(setOf("Saved since", "From elsewhere"), onPage { present.library.map { it.name }.toSet() })
    }

    /** An edit of one whose clock was ahead is the newer of the two, and a reading that ends after a later one is let go of. */
    @Test
    fun anEditStandsOverAClockAheadAndTheLastReadingBegunIsTaken() = runBlocking {
        val dir = File(root, "present").apply { mkdirs() }
        val ahead = System.currentTimeMillis() + 3_600_000
        val file = File(dir, "p-far.json")
        file.writeText(PresentCodec.encode(Presentation(id = "p-far", name = "From elsewhere", updatedAt = ahead)))
        val held = CopyOnWriteArrayList<Runnable>()
        val present = Presentations(dir, reading = object : CoroutineDispatcher() {
            override fun dispatch(context: CoroutineContext, block: Runnable) { held += block }
        })
        onPage { present.reload() }
        until("asked for") { held.size == 1 }
        held.single().run()
        until("read") { present.library.size == 1 }
        held.clear()
        onPage {
            present.openIt(present.library.single())
            present.reload()
        }
        until("asked for") { held.size == 1 }
        onPage {
            held.single().run()
            present.rename("Edited here")
            present.flushNow()
        }
        onPage { }
        assertEquals("Edited here" to "Edited here", onPage { present.open?.name.orEmpty() to present.library.single().name })
        // Two readings, the later ending first: what the earlier comes with after it is let go of.
        held.clear()
        onPage { present.close(); present.reload() }
        until("asked for") { held.size == 1 }
        onPage { present.reload() }
        until("asked for") { held.size == 2 }
        val text = file.readText()
        file.delete()
        held[1].run()
        until("read") { present.library.isEmpty() }
        file.writeText(text)
        held[0].run()
        repeat(3) { onPage { } }
        assertEquals(emptyList(), onPage { present.library })
    }

    /** What was written before a reading began is not put over what that reading saw: one another device has deleted since stays gone. */
    @Test
    fun aReadingBegunAfterAWriteSeesTheFolderAsItIs() = runBlocking {
        val dir = File(root, "present")
        val held = CopyOnWriteArrayList<Runnable>()
        val present = Presentations(dir, reading = object : CoroutineDispatcher() {
            override fun dispatch(context: CoroutineContext, block: Runnable) { held += block }
        })
        onPage { present.reload() }
        until("asked for") { held.size == 1 }
        // Written while the first reading goes on, which may not see it.
        onPage {
            present.create(Presentation(id = "p-gone", name = "Written here"))
            present.flushNow()
            present.close()
        }
        val file = File(dir, "p-gone.json")
        assertTrue(file.delete())
        onPage { present.reload() }
        until("asked for") { held.size == 2 }
        held[1].run()
        until("read") { present.library.isEmpty() }
        held[0].run()
        repeat(3) { onPage { } }
        assertEquals(emptyList(), onPage { present.library })
    }

    /** Deleted, the presentation that could not be saved leaves no word behind it, which stops every sync (B994); another's stays. */
    @Test
    fun aDeletedPresentationLeavesNoWordOfItsSave() = runBlocking {
        val dir = File(root, "present")
        val present = Presentations(dir)
        fun broken(id: String) = File(dir, "$id.json").writeText("{ not this version's")
        onPage { present.create(Presentation(id = "p-first", name = "First")) }
        present.renamed("Written")
        broken("p-first")
        present.renamed("Not saved")
        assertTrue(present.saving && present.saveProblem != null, "said")
        // Left for another that cannot be saved either: the word is the second's too.
        onPage { present.create(Presentation(id = "p-second", name = "Second")) }
        present.renamed("Written")
        broken("p-second")
        present.renamed("Not saved either")
        onPage { present.delete(present.library.first { it.id == "p-first" }) }
        assertTrue(present.saving && "p-second" in present.saveProblem.orEmpty(), "the other is still unsaved")
        onPage { present.create(Presentation(id = "p-third", name = "Third")) }
        present.renamed("Not saved")
        onPage { present.delete(present.library.first { it.id == "p-third" }) }
        onPage { present.flushNow() }
        assertTrue(present.saving && "p-second" in present.saveProblem.orEmpty(), "${present.saveProblem}")
        onPage { present.delete(present.library.first { it.id == "p-second" }) }
        assertTrue(!present.saving)
        assertNull(present.saveProblem)
        until("taken out") { dir.listFiles().orEmpty().none { it.name.endsWith(".json") } }
        assertNull(present.saveProblem)
    }

    /** One deleted while the folder is being read does not come back into the list (B649). */
    @Test
    fun aPresentationDeletedWhileTheFolderIsReadStaysGone() = runBlocking {
        val dir = File(root, "present").apply { mkdirs() }
        for (n in 1..300) File(dir, "p-$n.json").writeText(PresentCodec.encode(Presentation(id = "p-$n", name = "Made up $n")))
        val present = Presentations(dir)
        present.ensureLoaded()
        val gone = HashSet<String>()
        repeat(20) { k ->
            onPage {
                present.reload()
                present.reload()
                gone += "p-${k + 1}"
                present.delete(present.library.first { it.id == "p-${k + 1}" })
                present.reload()
            }
            repeat(15) {
                delay(4)
                assertEquals(emptyList(), onPage { present.library.map { it.id }.filter { it in gone } }, "back in the list")
            }
        }
        until("taken out") { (1..20).none { File(dir, "p-$it.json").exists() } }
        delay(300)
        assertEquals(280, onPage { present.library.size })
    }

    // ---- the duel left in play ------------------------------------------------------------------------------------------------

    private fun dealt(id: String): DuelHeader {
        val seat = SeatSetup("Made up", List(40) { 14558127 }, emptyList())
        return DuelHeader(id, 7L, listOf(seat, seat.copy(name = "Other")))
    }

    private suspend fun table(): Duels {
        val d = onPage { Duels(File(root, "duel")).also { it.load() } }
        delay(400)
        return d
    }

    /** A duel begun and one move made, and time for both to be written. */
    private suspend fun Duels.played(id: String) {
        onPage {
            start(dealt(id))
            act(listOf(DuelAction.Lp(0, delta = -100)), 0)
        }
        delay(800)
    }

    @Test
    fun aDuelLeftInPlayThatDoesNotReadIsSetAsideWhole() = runBlocking {
        val file = File(root, "duel/${Duels.CURRENT}")
        // The first of all: there is no file, and one is made and read back.
        val first = table()
        assertNull(onPage { first.problem })
        first.played("one")
        assertNull(onPage { first.problem })
        val whole = file.readText()
        assertEquals("one", table().game?.header?.id)
        assertEquals(whole, file.readText(), "reading writes nothing")
        for (text in unread(whole)) {
            file.writeText(text)
            val d = table()
            assertNull(d.game)
            assertTrue("kept in backups/unread" in onPage { d.problem }.orEmpty(), "${d.problem}")
            assertTrue(text in aside(), "kept whole")
            d.played("two")
            assertEquals("two", DuelCodec.decode(file.readText())?.header?.id, "and the next duel is kept")
            assertNull(onPage { d.problem })
            // Put back while the app is open: the next duel is kept as any other.
            file.writeText(whole)
            onPage { d.reload() }
            delay(400)
            assertEquals("one", d.game?.header?.id)
            d.played("three")
            assertEquals("three", DuelCodec.decode(file.readText())?.header?.id)
        }
    }

    private fun aside() = File(root, "backups/unread").listFiles().orEmpty().map { it.readText() }

    /** Come while the app is open, it is set aside as well; and sync, which goes by the documents there, hears nothing of it. */
    @Test
    fun aDuelThatCannotBeReadWhenTheNextIsWrittenIsSetAside() = runBlocking {
        val d = table()
        val file = File(root, "duel/${Duels.CURRENT}")
        file.parentFile.mkdirs()
        file.writeBytes(byteArrayOf(0x7b, -1, -2))
        d.played("one")
        assertEquals("one", DuelCodec.decode(file.readText())?.header?.id)
        val kept = File(root, "backups/unread").listFiles().orEmpty().single()
        assertEquals(listOf<Byte>(0x7b, -1, -2), kept.readBytes().toList(), "byte for byte")
        assertEquals(emptyList(), UnreadDocuments.names())
        assertFalse(UnreadDocuments.setAside(file) { DuelCodec.decode(it) != null }, "one that reads by now stays")
        assertTrue(file.isFile)
    }

    /** With no room to set it aside it is left as it is, the table goes on, and that the next is not kept is said. */
    @Test
    fun aDuelThatCannotBeSetAsideIsNotWrittenOver() = runBlocking {
        val file = File(root, "duel/${Duels.CURRENT}")
        file.parentFile.mkdirs()
        file.writeText("[]")
        File(root, "backups").writeText("in the way")
        val d = table()
        assertTrue("cannot be read" in onPage { d.problem }.orEmpty(), "${d.problem}")
        d.played("two")
        onPage { d.flushNow() }
        assertEquals("[]", file.readText(), "written over")
        assertTrue("This duel is not kept" in onPage { d.problem }.orEmpty(), "${d.problem}")
        assertEquals("two", d.game?.header?.id, "and the table goes on")
    }

    @Test
    fun aDuelInPlayAnotherProgramHoldsIsKeptOnceItIsLetGo() = runBlocking {
        val held = nobodys ?: return@runBlocking
        val file = File(root, "duel/${Duels.CURRENT}")
        file.parentFile.mkdirs()
        Files.createSymbolicLink(file.toPath(), held.toPath())
        val d = table()
        d.played("one")
        assertTrue(Files.isSymbolicLink(file.toPath()), "written over")
        file.delete()
        onPage { d.act(listOf(DuelAction.Lp(0, delta = -100)), 0) }
        delay(800)
        assertEquals("one", DuelCodec.decode(file.readText())?.header?.id)
    }

    /** What a power cut can leave: a file of nothing. There is nothing in it to lose, and it keeps nothing from being kept. */
    @Test
    fun aFileOfNothingIsNone() = runBlocking {
        for (text in listOf("", " \n", "\u0000\u0000\u0000")) {
            val duel = File(root, "duel/${Duels.CURRENT}").apply { parentFile.mkdirs(); writeText(text) }
            val d = table()
            assertNull(onPage { d.problem })
            d.played("one")
            assertEquals("one", DuelCodec.decode(duel.readText())?.header?.id)

            val slides = File(root, "present/p-made-up.json").apply { parentFile.mkdirs(); writeText(text) }
            val p = Presentations(slides.parentFile)
            onPage { p.create(Presentation(id = "p-made-up", name = "Made up")) }
            p.renamed("Written")
            assertNull(p.saveProblem)
            assertEquals("Written", PresentCodec.decode(slides.readText())?.name)

            val (_, s) = shootout()
            val hands = File(root, ShootoutPaths.file(DECK, null)).apply { parentFile.mkdirs(); writeText(text) }
            s.read()
            assertNull(s.problem)
            s.judge()
            until("kept") { ShootoutCodec.decode(hands.readText())?.trials?.size == 1 }
        }
    }

    // ---- and sync -------------------------------------------------------------------------------------------------------------

    /** A file left alone is not one that went: sync has it as it lies there, and one nobody can read stops it, never a deletion. */
    @Test
    fun aFileLeftAsItIsIsNotADeletionToSync() = runBlocking {
        val h = TestHolders.make(scope)
        val id = "p-left-" + System.nanoTime()
        val here = listOf("present/$id.json", "shootout/$id/alone.json", "ai/evidence/$id.json", "ai/proposals/$id.json", "duel/replays/$id.json")
        suspend fun sync() = NeueSyncLocal(h, SeenTimes(File(root, "seen.json")) { 1L }).snapshot()
        try {
            here.forEach { path -> File(Platform.dataDir, path).apply { parentFile.mkdirs(); writeText("[{\"cut") } }
            val items = sync()
            for (path in here) assertEquals("[{\"cut", items[path]?.bytes?.invoke()?.decodeToString(), path)
            val out = nobodys ?: return@runBlocking
            val file = File(Platform.dataDir, here.first())
            file.delete()
            Files.createSymbolicLink(file.toPath(), out.toPath())
            assertTrue(runCatching { sync() }.isFailure, "taken for deleted")
        } finally {
            here.forEach { File(Platform.dataDir, it).delete() }
            File(Platform.dataDir, "shootout/$id").delete()
        }
    }

    private companion object {
        const val DECK = "deck-made-up"
    }
}
