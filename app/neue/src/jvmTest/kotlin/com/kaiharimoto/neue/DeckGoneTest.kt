package com.kaiharimoto.neue

import com.kaiharimoto.neue.sync.KeptAside
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.site.SitePublish
import com.kaiharimoto.mastertool.core.site.SiteState
import com.kaiharimoto.mastertool.core.sync.SyncedDeck
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.mastertool.core.ydk.YdkDocument
import com.kaiharimoto.neue.ai.SecretStore
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.site.SitePublisher
import com.kaiharimoto.neue.sync.NeueSyncLocal
import com.kaiharimoto.neue.sync.SeenTimes
import io.ktor.client.HttpClient
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.client.engine.mock.toByteArray
import io.ktor.http.HttpMethod
import io.ktor.http.HttpStatusCode
import java.io.File
import java.nio.file.Files
import java.util.Base64
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/**
 * A deck deleted by way of its web is deleted as any other is (B426): it stayed on the builder, whose next save brought it
 * back; what Ai learned of it stayed on the disk; and its guide stayed on the person's site, for anyone to read.
 */
class DeckGoneTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val cards = List(40) { CardId(12580477) }
    private val site = File(Platform.dataDir, SitePublish.STATE)

    @AfterTest
    fun clear() {
        site.delete()
        SecretStore.remove(SitePublish.TOKEN)
    }

    private suspend fun until(what: String, holds: suspend () -> Boolean) =
        runCatching { withTimeout(20_000) { while (!holds()) delay(10) } }.getOrElse { throw AssertionError("never: $what", it) }

    private suspend fun joined(h: NeueHolders, web: DeckWeb, name: String): String {
        val made = CompletableDeferred<String>()
        h.webs.add(web.id, name, YdkDocument(Deck(cards, emptyList(), emptyList()))) { made.complete(it) }
        return withTimeout(5_000) { made.await() }
    }

    private suspend fun open(h: NeueHolders, id: String) {
        h.builder.opened(id)
    }

    /** The site as it is with [deck]'s guide up, before the holders read it. */
    private fun up(deck: String, token: Boolean = true) {
        site.parentFile.mkdirs()
        site.writeText(SitePublish.write(SiteState(repo = "someone/site", address = "https://example.org", deck = deck, title = "The guide to B")))
        if (token) SecretStore.put(SitePublish.TOKEN, "made-up") else SecretStore.remove(SitePublish.TOKEN)
    }

    /** A made-up repository: each page written to it, as it was; [status] for a write. */
    private class Repository(private val status: HttpStatusCode = HttpStatusCode.OK, private val wait: CompletableDeferred<Unit>? = null) {
        val asked = CompletableDeferred<Unit>()
        val pages = CopyOnWriteArrayList<String>()
        fun client() = HttpClient(MockEngine { request ->
            asked.complete(Unit)
            wait?.await()
            if (request.method == HttpMethod.Put && status == HttpStatusCode.OK && request.url.encodedPath.endsWith("index.html")) {
                val body = Json.parseToJsonElement(request.body.toByteArray().decodeToString()).jsonObject
                pages += Base64.getDecoder().decode(body.getValue("content").jsonPrimitive.content).decodeToString()
            }
            respond("{}", if (request.method == HttpMethod.Put) status else HttpStatusCode.NotFound)
        })
    }

    @Test
    fun aDeckTakenOutOfItsWebNeverComesBack() = runBlocking {
        val h = TestHolders.make(scope)
        val web = h.webs.create("Field")
        val a = joined(h, web, "Deck A")
        val b = joined(h, web, "Deck B")
        val notes = AiMemory.path(MemoryKind.GUIDE, b)
        h.ai.files.write(notes, "# Guide\n\n- Go second.\n")
        // What sync put aside of it, and of another deck.
        KeptAside.keep("ai/proposals/$b.json", "{}".encodeToByteArray(), "Desk", "1a2b3c4d")
        KeptAside.keep("shootout/$b/alone.json", "{}".encodeToByteArray(), "Desk", "1a2b3c4d")
        KeptAside.keep("ai/proposals/$a.json", "{}".encodeToByteArray(), "Desk", "1a2b3c4d")
        val aside = File(Platform.dataDir, KeptAside.FOLDER)
        h.neue.update { it.copy(defaultDeckId = b, covers = it.covers + (b to listOf(12580477))) }
        open(h, b)
        // Edits not yet saved go with it: moving the builder on must not keep them first, which would bring the deck back.
        h.builder.setCards(Deck(cards.take(39), emptyList(), emptyList()), "One out")
        assertTrue(h.builder.dirty)
        val done = CompletableDeferred<Unit>()
        h.webs.remove(web.id, b) { done.complete(Unit) }
        withTimeout(10_000) { done.await() }
        until("the builder moved on") { h.builder.deckId == a }
        h.builder.save()
        delay(300)
        assertNull(h.deps.deckRepository.byId(b), "the deck came back")
        assertNull(h.ai.files.read(notes), "what Ai learned of it stayed")
        assertEquals(listOf("$a (from Desk) 1a2b3c4d.json"), aside.walkTopDown().filter { it.isFile }.map { it.name }.toList())
        aside.deleteRecursively()
        assertNull(h.neue.prefs.defaultDeckId)
        assertFalse(b in h.neue.prefs.covers)
    }

    @Test
    fun aWebDeletedLeavesTheBuilderOnNoneOfItsDecks() = runBlocking {
        val h = TestHolders.make(scope)
        h.deps.deckRepository.save("own", "My own", Deck(cards, emptyList(), emptyList()))
        val web = h.webs.create("Field")
        val ids = listOf(joined(h, web, "Deck A"), joined(h, web, "Deck B"))
        open(h, ids[0])
        h.builder.setCards(Deck(cards.take(39), emptyList(), emptyList()), "One out")
        val done = CompletableDeferred<Unit>()
        h.webs.delete(web.id) { done.complete(Unit) }
        withTimeout(10_000) { done.await() }
        until("the builder moved on") { h.builder.deckId == "own" }
        delay(300)
        ids.forEach { assertNull(h.deps.deckRepository.byId(it)) }
    }

    @Test
    fun itsGuideComesOffThePersonsSite() = runBlocking {
        val h = TestHolders.make(scope)
        val web = h.webs.create("Field")
        val b = joined(h, web, "Deck B")
        up(b)
        val there = Repository()
        h.site.client = there::client
        assertEquals(b, h.site.state.deck)
        h.webs.remove(web.id, b)
        until("taken down") { h.site.state.deck == "" && h.site.working == null }
        assertEquals(1, there.pages.size)
        assertFalse("The guide to B" in there.pages.single(), "the page still names the guide")
    }

    @Test
    fun aGuideThatWouldNotComeDownIsNeverForgotten() = runBlocking {
        for (token in listOf(true, false)) {
            val h = TestHolders.make(scope)
            val web = h.webs.create("Field")
            val b = joined(h, web, "Deck B")
            up(b, token)
            h.site.client = Repository(HttpStatusCode.InternalServerError)::client
            h.webs.remove(web.id, b)
            until("the person is told") { "still up on your site" in h.neue.note?.message.orEmpty() }
            // Settings › Your site has its Take down for as long as the guide is up.
            assertEquals(b, h.site.state.deck)
            assertEquals("The guide to B", h.site.state.title)
        }
    }

    /** B430: what is up is never forgotten because the file that says so could not be read as the app opened. */
    @Test
    fun whatIsUpIsNeverWrittenOverByWhatCouldNotBeRead() = runBlocking {
        val nobodys = File("/proc/self/mem")
        if (!nobodys.exists()) return@runBlocking
        val h = TestHolders.make(scope)
        h.deps.deckRepository.save("b", "Deck B", Deck(cards, emptyList(), emptyList()))
        up("b")
        val aside = File(site.path + ".aside")
        site.renameTo(aside)
        Files.createSymbolicLink(site.toPath(), nobodys.toPath())
        val there = Repository()
        val held = SitePublisher(h).also { it.client = there::client }
        held.setRepo("someone/other", "main")
        assertTrue("could not be read just now" in h.neue.note?.message.orEmpty(), h.neue.note?.message)
        assertTrue(Files.isSymbolicLink(site.toPath()), "it is as it was")
        h.deps.deckRepository.delete("b")
        held.forgetDeck("b")
        site.delete()
        aside.renameTo(site)
        // Read again as Settings opens: the guide of the deck deleted meanwhile is known for up, and comes down.
        held.refresh()
        until("taken down") { held.state.deck == "" && held.working == null }
        assertEquals("someone/site", held.state.repo)
        assertEquals(1, there.pages.size)
    }

    /** B678: a deletion that a sync brings never changes the public page, and the person is told that the guide is still up. */
    @Test
    fun aDeckDeletedOnAnotherDeviceLeavesItsGuideUpAndThePersonIsTold() = runBlocking {
        val h = TestHolders.make(scope)
        h.deps.deckRepository.save("b", "Deck B", Deck(cards, emptyList(), emptyList()))
        h.deps.deckRepository.save("c", "Deck C", Deck(cards, emptyList(), emptyList()))
        up("b")
        val there = Repository()
        h.site.client = there::client
        val sync = NeueSyncLocal(h, SeenTimes(File(Files.createTempDirectory("seen").toFile(), "seen.json")) { 0L })
        h.site.refresh()
        assertFalse(h.site.orphan)
        // Another deck's deletion says nothing of the site.
        assertTrue(sync.apply(SyncedDeck.path("c"), null))
        assertNull(h.neue.note)
        assertTrue(sync.apply(SyncedDeck.path("b"), null))
        assertNull(h.deps.deckRepository.byId("b"))
        assertTrue("still up on your site" in h.neue.note?.message.orEmpty(), h.neue.note?.message)
        assertTrue("Settings › Your site" in h.neue.note?.message.orEmpty())
        delay(300)
        assertTrue(there.pages.isEmpty(), "a sync changed the public page")
        assertEquals("b", h.site.state.deck)
        // Settings says so from then on, a new start of the app too; the person's own Take down still works.
        val later = SitePublisher(h).also { it.client = there::client }
        later.refresh()
        assertTrue(later.orphan)
        later.takeDown()
        until("taken down") { later.state.deck == "" && later.working == null }
        assertEquals(1, there.pages.size)
    }

    /** B1038: a deck open here that another device deletes stays on the builder, and that it was deleted is said. */
    @Test
    fun aDeckOpenHereAndDeletedOnAnotherDeviceIsSaid() = runBlocking {
        val h = TestHolders.make(scope)
        for (id in listOf("b", "c")) h.deps.deckRepository.save(id, "Deck $id", Deck(cards, emptyList(), emptyList()))
        // Its guide is up on this device's site too: that stays said in Settings, and does not take this one's place.
        up("b")
        h.site.client = Repository()::client
        h.site.refresh()
        h.builder.load("b")
        until("open") { h.builder.deckId == "b" }
        val sync = NeueSyncLocal(h, SeenTimes(File(Files.createTempDirectory("seen").toFile(), "seen.json")) { 0L })
        assertTrue(sync.apply(SyncedDeck.path("c"), null))
        assertNull(h.neue.note)
        assertTrue(sync.apply(SyncedDeck.path("b"), null))
        assertNull(h.deps.deckRepository.byId("b"))
        assertTrue("“Deck b” was deleted on another device. It is still open here" in h.neue.note?.message.orEmpty(), h.neue.note?.message)
        assertEquals("b", h.builder.deckId)
    }

    /** One deleted on another device while its guide goes up: said once that is over, and the guide stays. */
    @Test
    fun aDeckDeletedElsewhereWhileItsGuideGoesUpIsSaidAfter() = runBlocking {
        val h = TestHolders.make(scope)
        h.deps.deckRepository.save("b", "Deck B", Deck(cards, emptyList(), emptyList()))
        up("")
        h.ai.files.write(GuideBook.path("b"), GuideBook.write(GuideBook("The guide to B", chapters = listOf(GuideBook.Chapter(title = "First")))))
        val wait = CompletableDeferred<Unit>()
        val there = Repository(wait = wait)
        h.site.client = there::client
        h.site.publish("b")
        withTimeout(20_000) { there.asked.await() }
        h.deps.deckRepository.delete("b")
        h.site.deletedElsewhere("b")
        assertNull(h.neue.note)
        wait.complete(Unit)
        until("the person is told") { "deleted on another device" in h.neue.note?.message.orEmpty() }
        assertEquals("b", h.site.state.deck)
        assertEquals(1, there.pages.size)
    }

    /** A deck that was deleted and came back, from a backup or a sync, keeps its guide. */
    @Test
    fun aDeckThatCameBackKeepsItsGuide() = runBlocking {
        val h = TestHolders.make(scope)
        up("b", token = false)
        val there = Repository()
        h.site.client = there::client
        h.site.forgetDeck("b")
        until("the person is told") { "still up on your site" in h.neue.note?.message.orEmpty() }
        h.deps.deckRepository.save("b", "Deck B", Deck(cards, emptyList(), emptyList()))
        SecretStore.put(SitePublish.TOKEN, "made-up")
        h.site.forgetDeck("another")
        delay(500)
        assertEquals("b", h.site.state.deck)
        assertTrue(there.pages.isEmpty())
    }

    @Test
    fun aGuideOnItsWayUpWhenItsDeckIsDeletedComesDown() = runBlocking {
        val h = TestHolders.make(scope)
        val web = h.webs.create("Field")
        val b = joined(h, web, "Deck B")
        up("")
        h.ai.files.write(GuideBook.path(b), GuideBook.write(GuideBook("The guide to B", chapters = listOf(GuideBook.Chapter(title = "First")))))
        val go = CompletableDeferred<Unit>()
        val there = Repository(wait = go)
        h.site.client = there::client
        h.site.publish(b)
        withTimeout(60_000) { there.asked.await() }
        h.webs.remove(web.id, b)
        until("the deck is gone") { h.deps.deckRepository.byId(b) == null }
        delay(200)
        go.complete(Unit)
        until("taken down") { there.pages.size == 2 && h.site.working == null }
        assertNotEquals(there.pages[0], there.pages[1])
        assertFalse("The guide to B" in there.pages[1])
        assertEquals("", h.site.state.deck)
    }

    @Test
    fun aGuideThatMayBeUpIsWrittenDownAsUp() = runBlocking {
        // The page was taken, and then an icon was not, or the page's own answer was lost.
        for (lost in listOf(false, true)) {
            val h = TestHolders.make(scope)
            val b = joined(h, h.webs.create("Field"), "Deck B")
            up("")
            h.ai.files.write(GuideBook.path(b), GuideBook.write(GuideBook("The guide to B", chapters = listOf(GuideBook.Chapter(title = "First")))))
            h.site.client = {
                HttpClient(MockEngine { request ->
                    val page = request.url.encodedPath.endsWith("index.html")
                    when {
                        request.method != HttpMethod.Put -> respond("{}", HttpStatusCode.NotFound)
                        page && lost -> throw java.io.IOException("reset")
                        page -> respond("{}", HttpStatusCode.OK)
                        else -> respond("{}", HttpStatusCode.InternalServerError)
                    }
                })
            }
            h.site.publish(b)
            until("over") { h.neue.note != null && h.site.working == null }
            assertEquals(b, h.site.state.deck, "lost: $lost")
            assertEquals("The guide to B", h.site.state.title)
        }
    }

    /** Critic A's: with no network nothing goes out, so the guide that was up is still the one named, and still comes down. */
    @Test
    fun aGuideThatNeverWentOutLeavesTheOneThatIsUp() = runBlocking {
        val h = TestHolders.make(scope)
        val web = h.webs.create("Field")
        val (a, b) = joined(h, web, "Deck A") to joined(h, web, "Deck B")
        up(a)
        h.ai.files.write(GuideBook.path(b), GuideBook.write(GuideBook("Another guide", chapters = listOf(GuideBook.Chapter(title = "First")))))
        var sent = 0
        h.site.client = { HttpClient(MockEngine { request -> if (request.method == HttpMethod.Put) sent++; throw java.io.IOException("no network") }) }
        h.site.publish(b)
        until("over") { h.neue.note != null && h.site.working == null }
        assertEquals(0, sent)
        assertEquals(a, h.site.state.deck, "nothing was sent, so A is what is up: " + h.site.said)
        assertEquals("The guide to B", h.site.state.title)
        val there = Repository()
        h.site.client = there::client
        h.webs.remove(web.id, a)
        until("taken down") { h.site.state.deck == "" && h.site.working == null }
        assertEquals(1, there.pages.size)
    }

    @Test
    fun aGuideThatWasRefusedLeavesTheOneBeforeIt() = runBlocking {
        val h = TestHolders.make(scope)
        val web = h.webs.create("Field")
        val (a, b) = joined(h, web, "Deck A") to joined(h, web, "Deck B")
        up(a)
        h.ai.files.write(GuideBook.path(b), GuideBook.write(GuideBook("Another guide", chapters = listOf(GuideBook.Chapter(title = "First")))))
        h.site.client = Repository(HttpStatusCode.Forbidden)::client
        h.site.publish(b)
        until("over") { h.neue.note != null && h.site.working == null }
        assertEquals(a to "The guide to B", h.site.state.deck to h.site.state.title)
    }

    @Test
    fun aDeckThatCameBackIsPublishedAsAnyOther() = runBlocking {
        val h = TestHolders.make(scope)
        val web = h.webs.create("Field")
        val b = joined(h, web, "Deck B")
        val there = Repository()
        up("")
        h.site.client = there::client
        h.webs.remove(web.id, b)
        until("the deck is gone") { h.deps.deckRepository.byId(b) == null }
        delay(300)
        // From a backup, say, with its guide, which the person puts up again.
        h.deps.deckRepository.save(b, "Deck B", Deck(cards, emptyList(), emptyList()))
        h.ai.files.write(GuideBook.path(b), GuideBook.write(GuideBook("The guide to B", chapters = listOf(GuideBook.Chapter(title = "First")))))
        h.site.publish(b)
        until("published") { h.site.state.deck == b && h.site.working == null }
        delay(500)
        assertEquals(b, h.site.state.deck, "taken down against the person's click")
        assertEquals(1, there.pages.size)
    }

    @Test
    fun aDeckDeletedByAiGoesTheSameWay() = runBlocking {
        val h = TestHolders.make(scope)
        h.deps.deckRepository.save("mine", "Mine", Deck(cards, emptyList(), emptyList()))
        up("mine")
        val there = Repository()
        h.site.client = there::client
        h.ai.session = AiSession("s-gone")
        h.neue.update { it.copy(ai = it.ai.copy(alwaysAllow = true)) }
        val said = h.ai.host.run(Part.ToolUse("t", "delete_deck", JsonObject(mapOf("deck_id" to JsonPrimitive("mine")))))
        assertFalse(said.isError, said.content)
        until("taken down") { h.site.state.deck == "" }
        assertTrue(there.pages.isNotEmpty())
    }
}
