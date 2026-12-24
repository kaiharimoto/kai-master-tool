package com.kaiharimoto.neue.mapper

import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import com.kaiharimoto.mastertool.core.duel.effects.FxPaths
import com.kaiharimoto.mastertool.core.duel.mapper.MapperPaths
import com.kaiharimoto.mastertool.core.duel.mapper.train.GateRecord
import com.kaiharimoto.mastertool.core.duel.mapper.train.TrainLadder
import com.kaiharimoto.mastertool.core.duel.mapper.train.TrainLoop
import com.kaiharimoto.mastertool.core.duel.mapper.train.TrainState
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import java.io.File
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * Ai's hands on the Mapper's training (I.10), on the real app: the switch is the person's, a round runs the person's Python
 * and is judged by the outside as well as Changes, and reading the run is reading.
 */
class AiTrainTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    private suspend fun NeueHolders.tool(name: String, vararg args: Pair<String, String>): Part.ToolResult =
        ai.host.run(Part.ToolUse("t-" + UUID.randomUUID(), name, JsonObject(args.associate { (k, v) -> k to JsonPrimitive(v) })))

    @Test
    fun aRoundNeverStartsWhileThePersonsSwitchIsOff() = runBlocking {
        val h = TestHolders.make(scope)
        assertFalse(h.neue.prefs.mapperTrain.on)
        val start = h.tool("train_start")
        assertTrue(start.isError, start.content)
        assertTrue("Only the person switches it on" in start.content || "Save the deck first" in start.content, start.content)
        assertFalse(h.training.running)
        assertFalse(h.neue.prefs.mapperTrain.on, "and Ai's call never switched it on")
        val status = h.tool("train_status")
        assertTrue(!status.isError || "Save the deck first" in status.content, status.content)
        // With the outside turned off, a round is not even offered: it runs the person's Python.
        h.neue.update { it.copy(ai = it.ai.copy(tiers = TierPrefs(outward = TierPrefs.OFF))) }
        val off = h.tool("train_start")
        assertTrue(off.isError && ToolTiers.refused(off.content) && "own Python" in off.content, off.content)
        // Reading the run and the held-out aggregates stays reading.
        val held = h.tool("eval_heldout")
        assertFalse(ToolTiers.refused(held.content), held.content)
    }

    /** A saved deck open in the builder, its second network waiting at the gate, and its first turned away by an earlier one. */
    private suspend fun waiting(h: NeueHolders): String {
        val id = "deck-gate-" + UUID.randomUUID().toString().take(8)
        h.deps.deckRepository.save(id, "Gate deck", Deck(emptyList(), emptyList(), emptyList()))
        h.builder.load(id)
        withTimeout(5_000) { while (h.builder.deckId != id) delay(10) }
        val dir = File(Platform.dataDir, "${FxPaths.FOLDER}/${MapperPaths.deck(id)}/${MapperPaths.TRAIN}")
        val store = FileTrainStore(dir)
        store.write(TrainLoop.STATE, TrainState(deckId = id, round = 2, phase = TrainState.GATING, candidate = 2).encode())
        store.write(TrainLoop.LADDER, TrainLadder(deckId = id, gates = listOf(GateRecord(candidate = 1, against = 0, promote = false, why = "An earlier verdict."))).encode())
        return id
    }

    /** What waits is read from the deck's files: the Training tab need never have been opened (B440). */
    @Test
    fun theGateFindsTheNetworkThatWaitsWithNoPageOpen() = runBlocking {
        val h = TestHolders.make(scope)
        waiting(h)
        // The trainer is off, so no Python is looked for: it says that, and never that nothing waits.
        val r = h.tool("train_gate")
        assertTrue(r.isError && "Python" in r.content, r.content)
        assertFalse("No network waits" in r.content, r.content)
    }

    /** A gate that judged nothing is said as that, never with the verdict of the gate before it (B441). */
    @Test
    fun aGateThatJudgedNothingNeverTellsAnEarlierVerdict() = runBlocking {
        if (MapperTrainer.python("") == null) return@runBlocking
        val h = TestHolders.make(scope)
        val id = waiting(h)
        h.neue.update { it.copy(mapperTrain = it.mapperTrain.copy(on = true)) }
        withContext(Dispatchers.Main) { h.training.check(probe = false) }?.join()
        withContext(Dispatchers.Main) { h.training.open(id) }
        withTimeout(5_000) { while (withContext(Dispatchers.Main) { h.training.state.candidate } != 2) delay(10) }
        // Network 2 is on no ladder, so nothing can be judged.
        val r = h.tool("train_gate")
        assertTrue(r.isError, r.content)
        assertTrue("Network 2 is not on the ladder" in r.content, r.content)
        assertFalse("Network 1" in r.content || "earlier verdict" in r.content, r.content)
    }
}
