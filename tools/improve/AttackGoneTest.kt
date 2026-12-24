// Prints what is left after the mends of B426 and B429. Copy it to app/neue/src/jvmTest/.../neue/ai/ and run it with
// tools/rewrite/neue-tests.sh '*AttackGoneTest'.
package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.course.*
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.site.*
import com.kaiharimoto.neue.*
import com.kaiharimoto.neue.platform.Platform
import io.ktor.client.HttpClient
import io.ktor.client.engine.mock.*
import io.ktor.http.*
import java.io.File
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.test.*
import kotlinx.coroutines.*
import kotlinx.serialization.json.*

class AttackGoneTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val site = File(Platform.dataDir, SitePublish.STATE)
    @AfterTest fun clear() { site.delete(); SecretStore.remove(SitePublish.TOKEN) }

    private fun h(id: String): NeueHolders = runBlocking {
        site.parentFile.mkdirs()
        site.writeText(SitePublish.write(SiteState(repo = "someone/site", address = "https://example.org")))
        SecretStore.put(SitePublish.TOKEN, "made-up")
        val h = TestHolders.make(scope)
        h.deps.deckRepository.save(id, "B", Deck(emptyList(), emptyList(), emptyList()))
        h.ai.files.write(GuideBook.path(id), GuideBook.write(GuideBook("The guide to B", chapters = listOf(GuideBook.Chapter(title = "First")))))
        h
    }
    private suspend fun idle(h: NeueHolders) { delay(300); withTimeout(60_000) { while (h.site.working != null) delay(20) }; delay(300) }

    /** The page went up; then: "icons" the icon's write fails, "lost" the page's answer never comes. */
    private fun part(how: String) = runBlocking {
        val id = "gone-$how"
        val h = h(id)
        val up = CopyOnWriteArrayList<String>()
        var down = false
        h.site.client = { HttpClient(MockEngine { r ->
            val page = r.url.encodedPath.endsWith("index.html")
            if (r.method == HttpMethod.Put && page) up += "page"
            when {
                down -> respond("{}", if (r.method == HttpMethod.Put) HttpStatusCode.OK else HttpStatusCode.NotFound)
                r.method == HttpMethod.Put && page && how == "lost" -> throw java.io.IOException("reset")
                r.method == HttpMethod.Put && !page -> respond("{}", HttpStatusCode.InternalServerError)
                else -> respond("{}", if (r.method == HttpMethod.Put) HttpStatusCode.OK else HttpStatusCode.NotFound)
            }
        }) }
        h.site.publish(id); idle(h)
        println("ATTACK $how: pages up=${up.size} state.deck='${h.site.state.deck}' said=${h.site.said}")
        down = true
        h.deps.deckRepository.delete(id); h.deckGone(id); idle(h)
        println("ATTACK $how after the deck is deleted: page writes=${up.size} (2 = taken down) state.deck='${h.site.state.deck}' note=${h.neue.note?.message}")
    }
    @Test fun icons() = part("icons")
    @Test fun lost() = part("lost")

    @Test fun thePersonsOwnSaveWhileANoteIsJudged() = runBlocking {
        val h = TestHolders.make(scope)
        val deck = "hand"
        h.deps.deckRepository.save(deck, "Hand", Deck(emptyList(), emptyList(), emptyList()))
        h.ai.session = AiSession("s-hand", mode = AiSession.MODE_TUNE, deckId = deck, deckName = "Hand")
        val path = AiMemory.path(MemoryKind.GUIDE, deck)
        var lost = 0; val rounds = 200
        for (n in 1..rounds) {
            h.ai.files.write(path, "# Guide\n\n- The first line.\n")
            val note = async(Dispatchers.Default) { h.ai.host.run(Part.ToolUse("n$n", "memory", JsonObject(mapOf("action" to JsonPrimitive("add"), "scope" to JsonPrimitive("guide"), "text" to JsonPrimitive("Ai's note $n."))))) }
            val mine = async(Dispatchers.Default) { delay(0L + n % 3); val now = h.ai.files.read(path); h.ai.saveByHand(path, now, now.orEmpty().trimEnd() + "\n- The person's own line.\n") }
            assertFalse(note.await().isError); mine.await()
            val t = h.ai.files.read(path).orEmpty()
            if ("The person's own line" !in t) lost++
        }
        println("ATTACK hand: the person's line lost in $lost of $rounds")
        h.ai.files.delete(path)
    }

    @Test fun autoSaveOn() = runBlocking {
        for (wait in listOf(0L, 1500L)) {
            val h = TestHolders.make(scope)
            h.neue.update { it.copy(autoSave = true) }
            h.deps.deckRepository.save("other", "Other", Deck(List(40) { com.kaiharimoto.mastertool.core.model.CardId(12580477) }, emptyList(), emptyList()))
            val web = h.webs.create("Field")
            val made = CompletableDeferred<String>()
            h.webs.add(web.id, "A", com.kaiharimoto.mastertool.core.ydk.YdkDocument(Deck(List(40) { com.kaiharimoto.mastertool.core.model.CardId(12580477) }, emptyList(), emptyList()))) { made.complete(it) }
            val a = made.await()
            h.builder.load(a); withTimeout(5000) { while (h.builder.deckId != a) delay(5) }
            h.builder.setCards(Deck(List(39) { com.kaiharimoto.mastertool.core.model.CardId(12580477) }, emptyList(), emptyList()), "One out")
            val done = CompletableDeferred<Unit>()
            if (wait == 0L) h.webs.remove(web.id, a) { done.complete(Unit) } else h.webs.delete(web.id) { done.complete(Unit) }
            withTimeout(10_000) { done.await() }; delay(wait + 500)
            println("ATTACK autosave: builder on ${h.builder.deckId}, deleted deck there=${h.deps.deckRepository.byId(a) != null}")
        }
    }
}
