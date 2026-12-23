package com.kaiharimoto.neue
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.ui.ImportedFile
import com.kaiharimoto.mastertool.ui.deckbuilder.KeepFirst
import java.util.UUID
import java.util.concurrent.ConcurrentLinkedQueue
import kotlin.coroutines.CoroutineContext
import kotlin.test.*
import kotlinx.coroutines.*

class AttackB624Test {
    class Gate : CoroutineDispatcher() {
        @Volatile var shut = false
        val q = ConcurrentLinkedQueue<Runnable>()
        override fun dispatch(context: CoroutineContext, block: Runnable) { if (shut) q += block else Dispatchers.IO.dispatch(context, block) }
        fun one() { q.poll()?.run() }
        fun open() { shut = false; while (true) (q.poll() ?: break).run() }
    }
    private val main = java.util.concurrent.Executors.newSingleThreadExecutor().asCoroutineDispatcher()
    private val scope = CoroutineScope(SupervisorJob() + main)
    @AfterTest fun finish() { scope.cancel(); main.close() }
    private val a = "a-" + UUID.randomUUID(); private val b = "b-" + UUID.randomUUID()
    private fun cards(vararg n: Int) = Deck(main = n.map { CardId(900000000 + it) })
    private val gate = Gate()
    private fun ui(f: () -> Unit) = runBlocking { withContext(main) { f() } }
    private fun until(w: () -> Boolean) = runBlocking { withTimeout(10_000) { while (!w()) delay(10) } }
    private fun size(h: NeueHolders, id: String) = runBlocking { h.deps.deckRepository.byId(id) }?.entry?.deck?.main?.size
    private fun made(auto: Boolean): NeueHolders {
        val h = TestHolders.make(scope, picked = ImportedFile("T.ydk", "#main\n900000003\n#extra\n!side\n"), io = gate)
        h.neue.update(persist = false) { it.copy(autoSave = auto) }
        runBlocking { h.deps.deckRepository.save(a, "First", cards(1, 2), null); h.deps.deckRepository.save(b, "Second", cards(3), null) }
        ui { h.builder.load(a) }; until { h.builder.deckId == a && !h.builder.dirty }
        return h
    }
    @Test fun editWhileSaving() {
        val h = made(false); ui { h.builder.setCards(cards(1)) }
        gate.shut = true; ui { h.builder.newDeck() }; until { gate.q.isNotEmpty() }
        ui { h.builder.setCards(cards(1, 2, 3, 4)) }
        gate.open(); until { h.builder.deckId == null }
        assertEquals(4, size(h, a))
    }
    @Test fun twoPresses() {
        for (auto in listOf(true, false)) { val h = made(auto); ui { h.builder.setCards(cards(1)) }
        gate.shut = true; ui { h.builder.newDeck(); h.builder.newDeck(); h.builder.load(b) }; until { gate.q.size >= 3 }
        gate.open(); until { h.builder.deckId == b }; Thread.sleep(200)
        assertEquals(1, size(h, a)); assertEquals(1, size(h, b)); assertEquals(b, h.builder.deckId); assertEquals(2, runBlocking { h.deps.deckRepository.all() }.size) }
    }
    @Test fun editWhileTheOtherIsRead() {
        val h = made(false)
        gate.shut = true; ui { h.builder.load(b) }; until { gate.q.isNotEmpty() }
        ui { h.builder.setCards(cards(1, 2, 3, 4)) }
        gate.open(); until { h.builder.deckId == b }
        println("ATTACK undo " + h.builder.canUndo)
        assertEquals(4, size(h, a), "the edit made while the other was read")
    }
    @Test fun aStaleQuestionDiscards() {
        val h = made(false)
        ui { h.builder.newDeck() }; until { h.builder.deckId == null }
        ui { h.builder.rename("Never"); h.builder.setCards(cards(1, 2, 3)); h.builder.newDeck() }
        assertNotNull(h.builder.asking)
        ui { h.openDeck(b) }; until { h.builder.deckId == b }
        ui { h.builder.setCards(cards(5, 6, 7)) }
        ui { h.builder.answer(save = false) }; Thread.sleep(300)
        println("ATTACK asked " + h.builder.asking?.name)
        assertTrue(size(h, b) == 3 || h.builder.deckId == b, "the deck of Ai's went with the old question")
    }
    @Test fun saveThenNew() {
        val h = made(false); ui { h.builder.setCards(cards(1)) }
        val heard = mutableListOf<Triple<String, String, Int>>()
        h.builder.afterEverySave = { id, n, d -> heard += Triple(id, n, d.main.size) }
        gate.shut = true; ui { h.builder.save(); h.builder.adoptDeck(cards(3, 4, 5, 6, 7), "Other") }; until { gate.q.size >= 2 }
        gate.open(); until { h.builder.deckId == null }; Thread.sleep(200)
        println("ATTACK heard " + heard.map { it.second to it.third })
        assertTrue(heard.all { it.second == "First" && it.third == 1 }, heard.toString())
    }
    @Test fun saveThenDiscard() {
        val h = made(false)
        val heard = mutableListOf<Triple<String, String, Int>>()
        ui { h.builder.newDeck() }; until { h.builder.deckId == null }
        ui { h.builder.rename("Never"); h.builder.setCards(cards(1, 2, 3)); h.builder.adoptDeck(cards(5), "Other") }
        h.builder.afterEverySave = { id, n, d -> heard += Triple(id, n, d.main.size) }
        gate.shut = true; ui { h.builder.save() }; until { gate.q.isNotEmpty() }
        ui { h.builder.answer(save = false) }
        gate.open(); Thread.sleep(300)
        println("ATTACK heard2 " + heard + " id " + h.builder.deckId + " " + h.builder.deckName)
        assertTrue(heard.all { it.second == "Never" }, heard.toString())
    }
}
