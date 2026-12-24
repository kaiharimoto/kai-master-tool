package com.kaiharimoto.neue.tools

import com.kaiharimoto.mastertool.core.duel.mapper.MapDeal
import com.kaiharimoto.mastertool.core.duel.mapper.MapperPaths
import com.kaiharimoto.mastertool.core.duel.mapper.train.GateDeal
import com.kaiharimoto.mastertool.core.duel.mapper.train.GateRecord
import com.kaiharimoto.mastertool.core.duel.mapper.train.GateSet
import com.kaiharimoto.mastertool.core.duel.mapper.train.HardwarePlan
import com.kaiharimoto.mastertool.core.duel.mapper.train.HardwareProbe
import com.kaiharimoto.mastertool.core.duel.mapper.train.MapperTrainPrefs
import com.kaiharimoto.mastertool.core.duel.mapper.train.ModelTier
import com.kaiharimoto.mastertool.core.duel.mapper.train.NetVersion
import com.kaiharimoto.mastertool.core.duel.mapper.train.TrainConfig
import com.kaiharimoto.mastertool.core.duel.mapper.train.TrainLadder
import com.kaiharimoto.mastertool.core.duel.mapper.train.TrainLoop
import com.kaiharimoto.mastertool.core.duel.mapper.train.TrainNote
import com.kaiharimoto.mastertool.core.duel.mapper.train.TrainState
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.neue.tools.DeckToolScenes.BEGAN
import com.kaiharimoto.neue.tools.DeckToolScenes.badly
import com.kaiharimoto.neue.tools.DeckToolScenes.call
import com.kaiharimoto.neue.tools.DeckToolScenes.chat

/** What the training's tools are asked, with no Python to be found, so that no round begins: a round is the trainer's own test. */
object TrainToolScenes {
    private val every = arrayOf("train_status", "train_start", "train_pause", "train_tune", "train_gate", "eval_heldout")
    // The plan is the person's: one made from the probe counts the cores of whatever runs this.
    private val plan = HardwarePlan(ModelTier.M, 128, 3, 45, true, "Mine", personal = true)
    private val probe = HardwareProbe("cuda", "Made-up card", 12L shl 30, 8, "9.9", 41.5)
    private fun settings(on: Boolean, probe: HardwareProbe? = null) = NeuePreferences(mapperTrain = MapperTrainPrefs(on = on, python = "/nowhere/python", probe = probe, plan = plan))

    private fun file(deck: String, name: String) = "effects/${MapperPaths.deck(deck)}/${MapperPaths.TRAIN}/$name"
    private fun record(candidate: Int, against: Int, promote: Boolean) = GateRecord(
        candidate, against, promote, wins = 9, losses = 2, ties = 4, p = 0.0327, bar = 0.025, score = 0.73, low = 0.6, high = 0.9, elo = 1170.0, eloLow = 1070.0, eloHigh = 1290.0, worseHeads = if (promote) emptyList() else listOf("bodies"),
        recall = 0.64, againstRecall = 0.5, valueError = mapOf("bodies" to 0.4), againstError = mapOf("bodies" to 0.3), hands = 15, budget = 20_000, attempts = 2, why = if (promote) "" else "Not enough of them.", at = BEGAN,
    )
    private val ladder = TrainLadder(
        deckId = "deck-lanterns",
        versions = listOf(
            NetVersion(1, "nets/1.onnx", "h", listOf("bodies"), "S", 1, 1200, promoted = true, recall = mapOf("a" to 0.5), valueError = mapOf("bodies" to 0.3), at = BEGAN),
            NetVersion(2, "nets/2.onnx", "h", listOf("bodies"), "M", 2, 2400, recall = mapOf("a" to 0.6), at = BEGAN + 1), NetVersion(3, "nets/3.onnx", "h", listOf("bodies"), "M", 3, 12, at = BEGAN + 2),
        ),
        inUse = 1, attempts = 1, gates = listOf(record(1, 0, true), record(2, 1, false)),
    )
    private fun state(phase: String, round: Int = 3, records: Int = 1234, log: Int = 8) = TrainState(
        deckId = "deck-lanterns", round = round, phase = phase, candidate = 3, records = records, config = TrainConfig(lr = 0.001, epochs = 6), said = if (round > 0) "Network 2 stays a file." else "",
        log = (1..log).map { TrainNote(BEGAN + it, if (it % 2 == 0) TrainState.AI else TrainState.LOOP, "Line $it") },
    )
    private val hands = GateSet(print = "p", budget = 20_000, hands = listOf(GateDeal(MapDeal(listOf(1, 2, 3, 4, 5)), listOf("x"), mapOf("bodies" to 2.0), 900, 0.5), GateDeal(MapDeal(listOf(2, 2, 3, 4, 5), false, 2L), listOf("y"), mapOf("bodies" to 1.0), 800, 0.25)), skipped = 3)
    private fun kept(state: TrainState) = mapOf(file("deck-lanterns", TrainLoop.STATE) to state.encode(), file("deck-lanterns", TrainLoop.LADDER) to ladder.encode(), file("deck-lanterns", TrainLoop.GATE) to hands.encode())

    private fun on(name: String, settings: NeuePreferences, open: String? = "deck-lanterns", files: Map<String, String> = emptyMap(), calls: List<Call>) =
        Scene(name, DeckToolScenes.decks, open, settings = settings, session = chat(), files = files, calls = calls)

    private val tunes = listOf(
        call("train_tune", "lr" to 0.5, "epochs" to 3, "weight_decay" to 0.02, "warmup_steps" to 50, "value_weight" to 2, "policy_weight" to 0.5, "val_fraction" to 0.9, "seed" to 7, "why" to "The curves were flat"),
        call("train_tune", "epochs" to 2.9), call("train_tune", "warmup_steps" to 99_999, "why" to " "), call("train_tune"), call("train_status"),
    )
    val scenes = listOf(
        on("words that are none", settings(false), calls = misshapen(*every)),
        on("never trained", settings(false), calls = every.flatMap { badly(it) } + every.map { call(it, "deck_id" to "open") } + call("train_status", "deck_id" to "deck-none") + tunes),
        on("no deck saved", settings(true), null, calls = every.map { call(it) } + call("train_status", "deck_id" to "deck-lanterns") + call("train_gate", "deck_id" to "deck-lanterns") + call("train_start", "deck_id" to "deck-lanterns")),
        on("rounds kept", settings(false, probe), files = kept(state(TrainState.IDLE)), calls = listOf(call("train_status"), call("eval_heldout"), call("train_gate"), call("train_pause"), call("train_start")) + tunes),
        on("a round paused", settings(true, probe), files = kept(state(TrainState.TRAINING, records = 0, log = 2)), calls = listOf(call("train_status"), call("train_start"), call("train_status"), call("train_gate"))),
        on("at the gate, with no Python", settings(true), files = kept(state(TrainState.GATING)), calls = listOf(call("train_status"), call("train_gate", "deck_id" to "deck-field"), call("train_start", "deck_id" to "deck-field"))),
        on("files that do not read", settings(false), files = mapOf(file("deck-lanterns", TrainLoop.STATE) to "{", file("deck-lanterns", TrainLoop.LADDER) to "[", file("deck-lanterns", TrainLoop.GATE) to "7"), calls = listOf(call("train_status"), call("eval_heldout"), call("train_tune", "epochs" to 3))),
    )
}
