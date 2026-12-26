package com.kaiharimoto.neue.stores

import com.kaiharimoto.mastertool.core.cards.BanlistDoc
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelRecord
import com.kaiharimoto.mastertool.core.duel.coach.ReviewBook
import com.kaiharimoto.mastertool.core.duel.mapper.puzzle.MapPuzzle
import com.kaiharimoto.mastertool.core.duel.match.series.SeriesRun
import com.kaiharimoto.mastertool.core.files.WholeFiles
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.Format
import com.kaiharimoto.mastertool.core.present.record.Take
import com.kaiharimoto.mastertool.core.shootout.teach.JudgeAblation
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutPriors
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutLog
import com.kaiharimoto.mastertool.core.site.SiteState
import com.kaiharimoto.mastertool.core.world.World
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.ai.AiFiles
import com.kaiharimoto.neue.ai.lab.Labs
import com.kaiharimoto.neue.banlist.BanlistCenter
import com.kaiharimoto.neue.companion.CompanionFile
import com.kaiharimoto.neue.companion.CompanionSession
import com.kaiharimoto.neue.duel.FileDuelStore
import com.kaiharimoto.neue.duel.Ladders
import com.kaiharimoto.neue.effects.Effects
import com.kaiharimoto.neue.lounge.LoungeHost
import com.kaiharimoto.neue.mapper.FileTrainStore
import com.kaiharimoto.neue.mapper.Mappers
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.present.PresentFiles
import com.kaiharimoto.neue.present.record.TakeLibrary
import com.kaiharimoto.neue.present.record.placedVideo
import com.kaiharimoto.neue.sync.FileFolderStore
import com.kaiharimoto.neue.sync.NeueSyncLocal
import com.kaiharimoto.neue.sync.SeenTimes
import com.kaiharimoto.neue.versions.DeckVersionStore
import com.kaiharimoto.neue.world.Worlds
import com.kaiharimoto.neue.world.desk.WorldDeskState
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.KSerializer
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonPrimitive
import java.io.File
import java.io.IOException
import java.lang.reflect.InvocationTargetException
import java.lang.reflect.Method
import java.nio.file.Files
import kotlin.coroutines.intrinsics.suspendCoroutineUninterceptedOrReturn
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * Every store that writes a file over an older one, its replacing refused as Windows refuses it while another program has the file open:
 * what the file held is still there, and nothing half-written lies beside it (B1082). Each used to delete the old one to make room. A
 * store is called by its own writer, private or not, so that one which goes back to a way of its own is seen here; that none
 * is left out is `WholeFilesLawTest`'s.
 */
class RefusedStoresTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val dir: File = Files.createTempDirectory("refused").toFile()
    private val place = WholeFiles.place
    private val pause = WholeFiles.pause.also { WholeFiles.pause = {} }

    @AfterTest
    fun finish() {
        WholeFiles.place = place
        WholeFiles.pause = pause
        scope.cancel()
        dir.deleteRecursively()
    }

    private val json = Json { ignoreUnknownKeys = true; coerceInputValues = true }

    private fun <T> made(of: KSerializer<T>, vararg named: Pair<String, Any>, by: Json = json, kind: String = "type"): T {
        val names: Map<String, JsonElement> = named.associate { (k, v) -> k to if (v is Number) JsonPrimitive(v) else JsonPrimitive("$v") }
        return by.decodeFromJsonElement(of, Samples(names, kind).of(of.descriptor))
    }

    /** [on]'s own [name], private or suspending as it may be. */
    private suspend fun call(on: Any, name: String, vararg given: Any?): Any? {
        val all = on.javaClass.declaredMethods.filter { it.name.substringBefore('$') == name && !it.isSynthetic }
        // A function inside it is compiled beside it under its name, and may take as many: what is given says which is meant.
        fun takes(m: Method) = given.withIndex().all { (i, v) -> v == null || m.parameterTypes[i].kotlin.javaObjectType.isInstance(v) }
        val m = all.firstOrNull { (it.parameterCount == given.size || it.parameterCount == given.size + 1 && it.parameterTypes.last().simpleName == "Continuation") && takes(it) }
            ?: error("${on.javaClass.simpleName} has no $name of ${given.size}")
        m.isAccessible = true
        return try {
            if (m.parameterCount == given.size) m.invoke(on, *given) else suspendCoroutineUninterceptedOrReturn { m.invoke(on, *given, it) }
        } catch (e: InvocationTargetException) {
            throw e.targetException
        }
    }

    /** [write] once, and once more refused; what is wrong with [file] after, or null. [again] is false where the same is written twice. */
    private suspend fun refused(file: File, write: suspend (Int) -> Unit): String? {
        write(1)
        if (!file.isFile) return "was not written to begin with"
        val before = file.readBytes()
        var asked = 0
        WholeFiles.place = { _, to -> if (to.canonicalFile == file.canonicalFile) asked++; throw IOException("${to.name} is held") }
        try {
            runCatching { write(2) }
        } finally {
            WholeFiles.place = place
        }
        return when {
            asked == 0 -> "was not asked for in one step"
            !file.isFile -> "GONE"
            !file.readBytes().contentEquals(before) -> "written over"
            file.parentFile.list().orEmpty().any { it.endsWith(".tmp") } -> "a half-written one is left"
            else -> null
        }
    }

    /** B1085: a review whose book was refused stood as running for good, and no other could begin. */
    @Test
    fun aReviewThatCannotBeKeptIsOnTheScreenAndTheNextCanBegin() = runBlocking {
        val h = TestHolders.make(scope)
        WholeFiles.place = { _, to -> throw IOException("${to.name} is held") }
        h.reviews.start("kept-nowhere", EveryStore.game("kept-nowhere", 9).record("", saved = Samples.AT))
        withTimeout(60_000) { while (h.reviews.running != null) delay(20) }
        assertTrue("could not be kept" in h.reviews.problem.orEmpty(), h.reviews.problem)
        assertTrue("kept-nowhere" in h.reviews.books, "what it came to is there")
        WholeFiles.place = place
        h.reviews.start("kept", EveryStore.game("kept", 9).record("", saved = Samples.AT))
        withTimeout(60_000) { while (h.reviews.running != null) delay(20) }
        assertEquals(null, h.reviews.problem)
        assertTrue(File(Platform.dataDir, "duel/coach/kept.json").isFile)
    }

    /** A finished video was deleted where the one before it is open in a player: an hour's render, gone. */
    @Test
    fun aFinishedVideoIsKeptUnderAFreeNameWhereItsPlaceIsHeld() {
        val half = File(dir, "half.mp4").apply { writeText("new") }
        val old = File(dir, "Take 1.mp4").apply { writeText("old") }
        WholeFiles.place = { from, to -> if (to == old) throw IOException("held") else place(from, to) }
        assertEquals("Take 1 (2).mp4", placedVideo(half, dir, old.name).name)
        assertEquals("old" to "new", old.readText() to File(dir, "Take 1 (2).mp4").readText())
        assertTrue(!half.exists())
        WholeFiles.place = place
        half.writeText("newer")
        assertEquals(old, placedVideo(half, dir, old.name))
        assertEquals("newer", old.readText())
    }

    @Test
    fun whatAFileHeldIsThereWhereItCannotBeReplaced() = runBlocking {
        val h: NeueHolders = TestHolders.make(scope)
        val moves = DuelCodec.json
        val wrong = sortedMapOf<String, String>()
        suspend fun case(name: String, file: File, write: suspend (Int) -> Unit) {
            runCatching { refused(file, write) }.getOrElse { "threw at first: $it" }?.let { wrong[name] = it }
        }
        fun own(name: String) = File(dir, name).also { it.mkdirs() }
        fun data(path: String) = File(Platform.dataDir, path)

        own("ai").let { d -> case("Ai's files", File(d, "MEMORY.md")) { AiFiles(d).write("MEMORY.md", "$it") } }
        own("duel").let { d -> case("the duel's files", File(d, "current.json")) { FileDuelStore(d).write("current.json", "$it") } }
        own("train").let { d -> case("training", File(d, "loop.json")) { FileTrainStore(d).write("loop.json", "$it") } }
        own("cloud").let { d -> case("the sync folder", File(d, "NeueMasterTool/devices/a.json")) { FileFolderStore(d).write("devices/a.json", byteArrayOf(it.toByte())) } }
        own("present").let { d -> case("a presentation", File(d, "a.json")) { PresentFiles.replace(File(d, "a.json"), byteArrayOf(it.toByte())) } }
        own("companion").let { d ->
            val f = File(d, "match.json")
            case("the companion's match", f) { CompanionFile(f).write(made(CompanionSession.serializer())) }
        }
        own("effects").let { d -> val e = Effects(d, own("fxcache")); val f = File(d, "1.js"); case("a card's effect", f) { call(e, "write", f, "$it") } }
        own("mapper").let { d -> val m = Mappers(d); val f = File(d, "library.json"); case("the Mapper's library", f) { call(m, "atomic", f, "$it") } }
        own("ladder").let { d -> val l = Ladders(d); val f = File(d, "ladder.json"); case("the ladder", f) { call(l, "atomically", f, "$it") } }
        own("banlists").let { d ->
            val b = BanlistCenter(d)
            case("a banlist", File(d, "tcg.json")) { call(b, "save", Format.TCG, made(BanlistDoc.serializer())) }
        }
        own("takes").let { d ->
            val t = TakeLibrary(d)
            case("a take", File(d, "p/takes/one/take.json")) { t.write(made(Take.serializer(), "Take.id" to "one", "Take.presentationId" to "p")) }
        }
        own("versions").let { d ->
            val v = DeckVersionStore(d)
            val deck = Deck(main = List(40) { CardId(Samples.CARD + it / 3) })
            val one = v.record("d", deck, "One", 1, null)!!
            val f = d.walkTopDown().first { it.isFile }
            case("a deck's version", f) { call(v, "write", one.copy(name = "Name $it")) }
        }
        own("world").let { d ->
            val w = Worlds(d)
            val world = made(World.serializer(), "World.id" to "w1")
            case("a world", File(d, "w1/world.json")) { call(w, "save", world.copy(title = "Title $it")) }
            val f = File(d, "w1/files/a.js")
            case("a world's file", f) { call(w, "put", f, "$it") }
            val desk = WorldDeskState(w)
            case("a world's desk", File(d, "w1/desk.json")) { call(desk, "writeNow", File(d, "w1"), "$it") }
        }
        own("lab").let { d -> val l = Labs(h, root = d); case("the lab's files", File(d, "a.json")) { l.write("a.json", "$it") } }
        own("seminars").let { d -> val f = File(d, "duel.json"); case("a seminar's duel", f) { h.seminars.writeWhole(f, "$it") } }
        own("lounge").let { d -> val l = LoungeHost(d, { error("no card is asked for") }); case("the Lounge's guests", File(d, "members.json")) { call(l, "writeMembers") } }
        own("operator").let { d -> val f = File(d, "inbox.jsonl"); case("Claude's inbox", f) { call(h.operator, "writeWhole", f, "$it") } }
        case("a review", data("duel/coach/one.json")) { call(h.reviews, "write", made(ReviewBook.serializer(), "replay" to "one", by = moves, kind = "t")) }
        case("a series", data("duel/series/one.json")) { call(h.series, "write", made(SeriesRun.serializer(), "id" to "one", by = moves, kind = "t")) }
        case("a puzzle", data("duel/puzzles/one.json")) {
            val record = moves.encodeToJsonElement(DuelRecord.serializer(), EveryStore.game("puzzle", 9).record("", saved = Samples.AT))
            val p = moves.decodeFromJsonElement(MapPuzzle.serializer(), Samples(mapOf("record" to record, "id" to JsonPrimitive("one"), "seat" to JsonPrimitive(0)), "t").of(MapPuzzle.serializer().descriptor))
            call(h.puzzles, "write", p)
        }
        case("Shootout's hands", data("shootout/a/alone.json")) { h.shootout.write("shootout/a/alone.json", made(ShootoutLog.serializer()).copy(deck = "$it"), null) }
        case("Shootout's priors", data("shootout/a/alone.priors.json")) { call(h.shootout.deckReading, "save", "a", null, made(ShootoutPriors.serializer())) }
        case("Shootout's ablation", data("shootout/a/alone.ablation.json")) { call(h.shootout.ablation, "save", "a", null, made(JudgeAblation.Run.serializer(), "id" to "run")) }
        case("the site", data("site/site.json")) { call(h.site, "save", made(SiteState.serializer())) }
        own("seen").let { d ->
            val seen = SeenTimes(File(d, "seen.json")) { 1L }
            val sync = NeueSyncLocal(h, seen)
            case("a file sync brings", data("ai/came.md")) { call(sync, "write", data("ai/came.md"), byteArrayOf(it.toByte())) }
            case("what sync saw", File(d, "seen.json")) { n ->
                seen.file("a$n", File(d, "a").apply { writeText("$n") })
                seen.save()
            }
        }
        case("a backup's file put back", data("ai/refused.md")) { call(h.backups, "put", data("ai/refused.md"), byteArrayOf(it.toByte())) }
        assertEquals(emptyMap(), wrong.toMap())
    }
}
