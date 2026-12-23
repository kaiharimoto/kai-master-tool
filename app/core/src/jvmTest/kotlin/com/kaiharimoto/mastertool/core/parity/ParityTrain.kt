package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelRules
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import com.kaiharimoto.mastertool.core.duel.effects.FxEngine
import com.kaiharimoto.mastertool.core.duel.effects.FxEntry
import com.kaiharimoto.mastertool.core.duel.effects.FxRead
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.effects.FxReport
import com.kaiharimoto.mastertool.core.duel.effects.FxRules
import com.kaiharimoto.mastertool.core.duel.effects.FxTrust
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishDeck
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishKit
import com.kaiharimoto.mastertool.core.duel.mapper.BoardFilter
import com.kaiharimoto.mastertool.core.duel.mapper.BoardPreset
import com.kaiharimoto.mastertool.core.duel.mapper.BoardTraits
import com.kaiharimoto.mastertool.core.duel.mapper.MapDeal
import com.kaiharimoto.mastertool.core.duel.mapper.MapMoves
import com.kaiharimoto.mastertool.core.duel.mapper.MapSearch
import com.kaiharimoto.mastertool.core.duel.mapper.Mapper
import com.kaiharimoto.mastertool.core.duel.mapper.MapperPaths
import com.kaiharimoto.mastertool.core.duel.mapper.MapperPresets
import com.kaiharimoto.mastertool.core.duel.mapper.MapperSetup
import com.kaiharimoto.mastertool.core.duel.mapper.MapperVocab
import com.kaiharimoto.mastertool.core.duel.mapper.StarterRun
import com.kaiharimoto.mastertool.core.duel.mapper.TrainingExport
import com.kaiharimoto.mastertool.core.duel.mapper.compare.CompareWords
import com.kaiharimoto.mastertool.core.duel.mapper.compare.Comparison
import com.kaiharimoto.mastertool.core.duel.mapper.compare.CoverageGuard
import com.kaiharimoto.mastertool.core.duel.mapper.compare.Paired
import com.kaiharimoto.mastertool.core.duel.mapper.compare.Variants
import com.kaiharimoto.mastertool.core.duel.mapper.train.*
import com.kaiharimoto.mastertool.core.duel.search.ladder.Bench
import com.kaiharimoto.mastertool.core.sync.Sha256
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/*
 * R7.10a, the Mapper's training: what a network must pass (`train-gate`), the trainer's lines and all of it in words
 * (`train-words`), how a network is asked and what it learns from (`train-prior`), the loop from any point of its state file
 * (`train-loop`), and a deck's mapper files with a comparison in words (`mapper-files`). The cards are FxRef's, made up; the
 * trainer, the network and the folder are made up here, and the same in the port's runner.
 *
 * A number that a logarithm or a power had a part in is `near`; what is decided from it is exact.
 */
internal object ParityTrain {
    fun lanes(): List<ParityLane> = listOf(gate(), words(), prior(), loop(), files())

    private fun lane(name: String, kotlin: String, asked: (Asking) -> Unit) = ParityLane(name, "com.kaiharimoto.mastertool.core.duel.mapper: $kotlin", Asking().also(asked).cases)

    /** A document's own numbers, each decimal held near: a rating is written into the ladder's file. */
    private fun near(e: JsonElement): Any? = when (e) {
        is JsonNull -> null
        is JsonObject -> e.mapValues { near(it.value) }
        is JsonArray -> e.map(::near)
        is JsonPrimitive -> if (e.isString) e.content else if (e.content == "true" || e.content == "false") e.content == "true" else e.content.toLongOrNull() ?: Near(e.content.toDouble())
    }
    private fun near(text: String): Any? = near(Json.parseToJsonElement(text))

    private fun verdict(v: GateVerdict) = listOf(v.promote, v.wins, v.losses, v.ties, Near(v.p), v.bar, v.score, v.low, v.high, Near(v.elo), Near(v.eloLow), Near(v.eloHigh), v.regressed, v.worseHeads, v.why)
    private fun rows(m: Map<String, Double>) = m.toList()

    // ---- train-gate ----------------------------------------------------------------------------------------------------

    private fun gate() = lane("train-gate", "FrontRecall, GateHand, Elo, TrainGate, HeldOut, GateRun.verdict, GateRecord, TrainLadder, GateSet's file") { a ->
        val founds = listOf(emptyMap(), mapOf("a" to 0), mapOf("a" to 10, "b" to 90, "c" to 100), mapOf("a" to 250, "b" to -5), mapOf("x" to 1))
        val fronts = listOf(emptyList(), listOf("a"), listOf("a", "b", "c"), listOf("b", "a", "b"))
        a.ask("front recall", "auc", "fronts" to fronts, "found" to founds.map { it.toList() }, "budgets" to listOf(100, 1, 0, -3)) { fronts.map { f -> founds.map { x -> listOf(100, 1, 0, -3).map { FrontRecall.auc(f.toSet(), x, it) } } } }
        val shares = listOf(0.0, 0.005, 0.01, 0.25, 0.5, 0.75, 0.99, 1.0, Double.NaN)
        a.ask("ratings", "elo", "shares" to shares, "diffs" to listOf(-800.0, -1.0, 0.0, 200.0)) { listOf(shares.map { Near(Elo.diff(it)) }, listOf(-800.0, -1.0, 0.0, 200.0).map { Near(Elo.expected(it)) }) }
        val counts = listOf(0 to 0, 1 to 0, 0 to 1, 5 to 5, 9 to 1, 20 to 10, 38 to 2, 200 to 150, 0 to 9)
        a.ask("the sign test", "sign", "of" to counts.map { it.toList() }) { counts.map { (w, l) -> Near(TrainGate.signTest(w, l)) } }
        val bars = listOf(0.05, 0.025, 0.0083333, 0.00002, 0.0, -1.0, 1.0, 0.123, 0.5)
        a.ask("a bar, and a chance in words", "bar", "attempts" to listOf(-1, 0, 1, 2, 3, 10, 100), "chances" to bars) { listOf(listOf(-1, 0, 1, 2, 3, 10, 100).map(TrainGate::spend), bars.map(TrainGate::percent), listOf(TrainGate.ALPHA, TrainGate.ERROR_SLACK, TrainGate.ERROR_NEGLIGIBLE, GateHand.TIE, Elo.BASE), TrainGate.MIN_HANDS) }

        fun judge(name: String, hands: List<GateHand>, regressed: List<String> = emptyList(), error: Map<String, Double> = mapOf("negates" to 0.3), current: Map<String, Double> = mapOf("negates" to 0.3), attempts: Int = 1, heads: List<String> = listOf("negates")) =
            a.ask("judged: $name", "judge", "hands" to hands.map { listOf(it.hand, it.candidate, it.current, it.budget) }, "regressed" to regressed, "error" to rows(error), "current" to rows(current), "attempts" to attempts, "heads" to heads) {
                val v = TrainGate.judge(hands, regressed, error, current, attempts, heads)
                val rated = TrainGate.rate(Rated(3, 1010.5, 990.0, 1031.25), 4, v, hands.size, 9L)
                listOf(verdict(v), hands.map { it.score }, near(Json.encodeToString(Rated.serializer(), rated)))
            }
        fun hands(wins: Int, losses: Int, ties: Int = 0) = List(wins + losses + ties) { i -> if (i < wins) GateHand("h$i", 0.7, 0.5, 300) else if (i < wins + losses) GateHand("h$i", 0.4, 0.5, 300) else GateHand("h$i", 0.5, 0.5 + 5e-10, 300) }
        judge("no hands", emptyList()); judge("too few", hands(29, 0)); judge("enough", hands(30, 0)); judge("a clear edge", hands(38, 2)); judge("an edge at the bar", hands(20, 10)); judge("an edge just past it", hands(27, 13)); judge("all level", hands(0, 0, 40)); judge("worse", hands(3, 37))
        for (k in 1..6) judge("a narrow edge, attempt $k", hands(29, 11), attempts = k)
        judge("a number that is none", hands(35, 0) + GateHand("x", Double.NaN, 0.5, 300)); judge("two that are none", hands(35, 0) + GateHand("x", Double.NaN, 0.5, 300) + GateHand("y", 0.4, Double.POSITIVE_INFINITY, 300))
        judge("two budgets", hands(35, 0) + GateHand("x", 0.5, 0.4, 20) + GateHand("y", 0.5, 0.4, 100)); judge("a board lost", hands(38, 2), listOf("the Sage board")); judge("two boards lost", hands(38, 2), listOf("a", "b"))
        judge("a head worse", hands(38, 2), error = mapOf("negates" to 0.32)); judge("a head as much worse as may be", hands(38, 2), error = mapOf("negates" to 0.315)); judge("a head a little off nothing", hands(38, 2), error = mapOf("negates" to 0.02), current = mapOf("negates" to 0.0)); judge("a head off nothing", hands(38, 2), error = mapOf("negates" to 0.021), current = mapOf("negates" to 0.0))
        judge("a head whose other is no number", hands(38, 2), current = mapOf("negates" to Double.NaN)); judge("heads missing", hands(38, 2), error = mapOf("removal" to 0.1), current = mapOf("negates" to 0.3, "bodies" to 0.2), heads = listOf("removal", "negates")); judge("a head that is no number", hands(38, 2), error = mapOf("negates" to Double.NaN)); judge("a head whose other is none", hands(38, 2), current = mapOf("negates" to Double.NEGATIVE_INFINITY))
        for ((i, r) in ParityStir.made("judged") { _, r -> listOf(r) }.withIndex()) {
            val n = 25 + r.below(20); val edge = r.below(10)
            judge("drawn $i", List(n) { GateHand("h$it", r.below(20 + edge) / 20.0, r.below(20) / 20.0, if (r.below(900) == 0) 1 else 300) }, List(if (r.below(6) == 0) r.below(3) else 0) { "b$it" }, BoardTraits.HEADS.filter { r.below(40) > 0 }.associateWith { r.below(30) / 100.0 }, BoardTraits.HEADS.filter { r.below(40) > 0 }.associateWith { (r.below(30) + 8) / 100.0 }, 1 + r.below(4), BoardTraits.HEADS)
        }

        val deals = listOf(MapDeal(listOf(900000003, 900000001), false, 9, listOf(900000002)), MapDeal(listOf(900000001, 900000003), false, 1), MapDeal(listOf(900000001, 900000003)), MapDeal(emptyList(), true, 1, listOf(900000005, 900000004)))
        val lines = deals.map { "{\"v\":1,\"hand\":\"${TrainingExport.handId(it)}\",\"step\":0}" } + listOf("{\"hand\":\"900000001/1st\"}", "{}", "{\"hand\": \"900000001.900000003/2nd\"}", "", "{\"hand\":\"900000001.900000003+7/2nd\"}")
        val ids = listOf("a/b/c", "a+b+c/1st", "x", "", "+a/", "/2nd")
        a.ask("held out by the hand's own cards", "held", "deals" to deals.map(::said), "keys" to listOf(HeldOut.key(deals[0])), "lines" to lines, "ids" to ids) {
            val held = HeldOut(setOf(HeldOut.key(deals[0])))
            listOf(deals.map { HeldOut.key(it) }, deals.map(TrainingExport::handId), deals.map { held.holds(it) }, held.leaks(lines), ids.map(HeldOut::keyOf))
        }

        val keys = (1..40).map { "h$it" }
        fun measured(at: (Int) -> Double, error: Double) = Measured(keys.associateWith { at(it.drop(1).toInt()) }, BoardTraits.HEADS.associateWith { error })
        val current = keys.associateWith { 0.5 }
        val error = BoardTraits.HEADS.associateWith { 0.5 }
        val nets = listOf(
            Triple("one that passes", measured({ if (it < 3) 0.4 else 0.7 }, 0.3), 0), Triple("one that fails", measured({ if (it < 14) 0.4 else 0.6 }, 0.3), 1), Triple("one whose numbers are none", measured({ Double.NaN }, Double.NaN), 1),
            Triple("one on fewer hands", Measured(keys.take(33).associateWith { 0.9 }, error + ("negates" to Double.POSITIVE_INFINITY)), 0), Triple("one judged against nothing on the ladder", measured({ 0.9 }, 0.1), 7), Triple("one that passes after", measured({ 0.9 }, 0.1), 1),
        )
        a.ask("networks judged one after another", "ladder", "current" to rows(current), "error" to rows(error), "nets" to nets.map { (_, m, against) -> listOf(rows(m.recall), rows(m.valueError), against) }) {
            var l = TrainLadder(deckId = "pond")
            nets.mapIndexed { i, (_, m, against) ->
                val v = l.next()
                l = l.made(NetVersion(v, "nets/net-$v.onnx", "hash", BoardTraits.HEADS, "S", v, 10 * v, at = 5L))
                val verdict = GateRun.verdict(m, current, error, if (i == 1) listOf("b") else emptyList(), l.attempts + 1, 300)
                val record = GateRecord.of(v, against, verdict, m, current, error, 300, l.attempts + 1, 6L + i)
                l = l.judged(l.byVersion(v)!!, record, verdict)
                listOf(verdict(verdict), near(l.encode().replace("NaN", "null").replace("Infinity", "null")), l.next(), l.inUse, l.lastGate?.candidate, l.rated(0)?.elo, l.rated(99)?.elo, TrainLadder.decode(l.encode()) == l)
            }
        }
        val net = "{\"version\":1,\"file\":\"nets/net-1.onnx\",\"vocabHash\":\"ab\",\"heads\":[\"negates\"],\"tier\":\"S\",\"round\":1,\"records\":40,\"rated\":{\"version\":1,\"elo\":1012.5,\"low\":990.0,\"high\":1035.0,\"parent\":0,\"hands\":40,\"at\":3},\"promoted\":true,\"gateSet\":\"p\",\"recall\":{\"h1\":0.5},\"valueError\":{\"negates\":NaN,\"b\":-Infinity},\"at\":2}"
        val ladders = listOf("{}", "{\"version\":1,\"deckId\":\"d\",\"versions\":[$net],\"inUse\":1,\"attempts\":2,\"gates\":[{\"candidate\":1,\"promote\":true,\"wins\":38,\"p\":1.0E-4,\"why\":\"x\",\"regressed\":2,\"worseHeads\":[\"a\"]},{\"candidate\":2}]}", "{\"versions\":[{}]}", "{\"later\":1,\"version\":9}", "x", "{\"versions\":[{\"version\":1,\"rated\":null}]}", "{\"versions\":[{\"version\":4},{\"version\":2}]}")
        for (t in ladders + ParityStir.documents("ladders", ladders.take(2))) a.ask("a ladder read and written", "ladderFile", "text" to t) { TrainLadder.decode(t)?.let { listOf(it.encode(), it.next()) } }
        val sets = listOf("{}", "{\"version\":1,\"print\":\"p\",\"budget\":300,\"hands\":[{\"deal\":{\"hand\":[900000001],\"first\":false,\"seed\":5,\"fodder\":[900000002]},\"front\":[\"k\"],\"most\":{\"interruptions\":2.0,\"negates\":1.0},\"moves\":7,\"bare\":0.25},{\"deal\":{\"hand\":[900000003]},\"most\":{\"interruptions\":0.0}}],\"skipped\":3}", "{\"hands\":[{}]}", "[]", "{\"hands\":[{\"deal\":{\"hand\":[1]},\"most\":{\"interruptions\":NaN}},{\"deal\":{\"hand\":[1]},\"bare\":0.5}]}")
        for (t in sets + ParityStir.documents("gate sets", sets.take(2))) a.ask("a gate set read and written", "setFile", "text" to t) { GateSet.decode(t)?.let { listOf(it.encode(), it.heads(), rows(it.bare), it.hands.map { h -> h.key }) } }
        a.ask("the gate's own numbers", "constants") { listOf(GateSet.VERSION, GateSet.GATE_SEED, GateSet.GATE_BUDGET, GateSet.EXHAUSTIVE_BUDGET, GateSet.HANDS, GateSet.DEALS, TrainLadder.VERSION) }
    }

    private fun said(d: MapDeal) = listOf(d.hand, d.first, d.seed, d.fodder)

    // ---- train-words ---------------------------------------------------------------------------------------------------

    private fun event(e: TrainEvent?): Any? = when (e) {
        null -> null
        is TrainEvent.Start -> listOf("start", e.tier, e.records, e.skipped)
        is TrainEvent.Step -> listOf("step", e.step, e.loss, e.policyLoss, e.valueLoss, e.lr, e.stepsPerSecond)
        is TrainEvent.Eval -> listOf("eval", e.step, e.valLoss, e.top1, rows(e.valueError), e.objective, rows(e.baseline), e.heldOut)
        is TrainEvent.Done -> listOf("done", e.checkpoint, e.finished, e.stopped)
        is TrainEvent.Failed -> listOf("failed", e.error)
        is TrainEvent.Other -> listOf("other", e.text)
    }

    private fun step(n: Int, loss: String) = "{\"event\":\"step\",\"step\":$n,\"loss\":$loss,\"policy_loss\":1.0,\"value_loss\":0.5,\"lr\":0.0003,\"steps_per_s\":42.04}"
    private fun eval(n: Int, objective: String, more: String = "") = "{\"event\":\"eval\",\"step\":$n,\"val_loss\":0.95,\"val_objective\":$objective,\"val_policy_top1\":0.625$more}"

    private fun words() = lane("train-words", "train: TrainConfig, TrainEvent, TrainCurves, Exported, HardwareProbe, HardwarePlan, MapperTrainPrefs and TrainWords") { a ->
        val configs = listOf(
            "{}", "{\"lr\":5.0,\"batch\":1,\"epochs\":999,\"weightDecay\":-1.0,\"warmupSteps\":99999,\"valueWeight\":11.0,\"policyWeight\":-0.5,\"seed\":-7,\"maxMinutes\":0,\"valFraction\":0.9}", "{\"lr\":1.0E-9,\"batch\":5000,\"epochs\":0,\"weightDecay\":0.5,\"warmupSteps\":-1,\"valueWeight\":2.5,\"maxMinutes\":5000,\"valFraction\":0.01}",
            "{\"lr\":NaN,\"weightDecay\":Infinity,\"valueWeight\":-Infinity,\"policyWeight\":NaN,\"valFraction\":NaN}", "{\"lr\":3.0E-4,\"weightDecay\":0.0}",
        )
        val loose = Json { ignoreUnknownKeys = true; allowSpecialFloatingPointValues = true }
        for (t in configs + ParityStir.documents("training settings", configs.take(3))) a.ask("settings held inside their bounds", "config", "text" to t) { runCatching { loose.decodeFromString(TrainConfig.serializer(), t) }.getOrNull()?.let { listOf(loose.encodeToString(TrainConfig.serializer(), it.bounded()), it.json()) } }
        a.ask("the bounds in words, and the check", "said") { listOf(TrainConfig.LIMITS, TrainWords.INSTALL, TrainWords.MODULES, TrainWords.CHECK, HardwarePlan.SLOW_STEPS, HardwarePlan.PHONE_INT8) }

        val events = listOf(
            step(10, "1.5"), " ${eval(6, "0.9")}\n", "{\"event\":\"start\",\"tier\":\"S\",\"records_train\":12,\"records_val\":2,\"skipped\":1}", "{\"event\":\"start\",\"records_train\":2147483647,\"records_val\":2}", eval(4, "0.5", ",\"member\":2"), eval(4, "null", ",\"split\":\"train\""),
            eval(4, "\"0.5\"", ",\"split\":\"val\",\"val_value_mae\":{\"interruptions\":0.3,\"negates\":\"x\",\"bodies\":\"0.2\"},\"val_value_baseline_mae\":{\"interruptions\":0.2}"), "{\"event\":\"done\",\"checkpoint\":\"/x/c.pt\"}", "{\"event\":\"done\",\"checkpoint\":\"/x/c.pt\",\"finished\":false,\"stopped\":\"TRUE\"}",
            "{\"event\":\"error\",\"message\":\"no records\"}", "{\"event\":\"error\",\"error\":\"bad\",\"message\":\"no records\"}", "{\"event\":\"error\",\"error\":\" \"}", "{\"event\":7}", "{\"event\":\"warmup\"}", "[]", "", " a warning ", step(3, "NaN"), step(3, "[]"), "{\"event\":\"done\",\"checkpoint\":3,\"finished\":0}", "{\"event\":\"step\",\"step\":\" 4 \",\"loss\":\"1e1\"}", "{\"event\":\"step\",\"step\":1.0}",
        )
        for (t in events + ParityStir.documents("trainer lines", events.filter { it.trim().startsWith("{") })) a.ask("a line the trainer printed", "event", "line" to t) { event(TrainEvent.parse(t)) }
        val exports = listOf(
            "{\"event\":\"exported\",\"ok\":true,\"vocab_hash\":\"ab\",\"heads\":\"negates,,bodies,\",\"tier\":\"M\",\"bytes\":2600000}", "{\"event\":\"exported\",\"ok\":false,\"fp32_max_abs_diff\":0.5}", "{\"event\":\"exported\",\"fp32_max_abs_diff\":null}", "{\"event\":\"exported\",\"ok\":\"true\",\"bytes\":\" 7 \"}",
            "{\"event\":\"error\",\"message\":\"no such file\"}", "{\"event\":\"error\",\"message\":\" \"}", " Traceback\n", "", "z".repeat(400), "{\"event\":\"exported\",\"ok\":true,\"heads\":[\"a\"],\"bytes\":1.5}", "{\"event\":\"exported\",\"fp32_max_abs_diff\":[]}",
        )
        for (t in exports + ParityStir.documents("export lines", exports.filter { it.startsWith("{") })) a.ask("what the export said", "export", "line" to t) { Exported.parse(t).let { listOf(it.ok, it.vocabHash, it.heads, it.tier, it.bytes, it.error) } }

        fun curves(name: String, vararg of: String) = a.ask("a round's curves: $name", "curves", "lines" to of.toList()) {
            val c = TrainCurves().also { c -> of.forEach { c.add(TrainEvent.parse(it)) } }
            listOf(TrainWords.curves(c), c.plateaued(), c.plateaued(1), c.diverged(), c.overfitting(), c.overfitting(1), event(c.done), c.failed?.error, c.steps.size, c.evals.size)
        }
        curves("nothing"); curves("no step", eval(1, "0.5")); curves("a step", step(20, "1.23456")); curves("an evaluation", step(20, "1.5"), eval(20, "1.2345", ",\"val_value_mae\":{\"interruptions\":0.3,\"negates\":0.1,\"bodies\":0.9},\"val_value_baseline_mae\":{\"interruptions\":0.2,\"negates\":0.1}"))
        curves("on the training's own hands", step(20, "1.5"), eval(20, "1.2", ",\"split\":\"train\"")); curves("falling", step(1, "3.0"), eval(1, "0.9"), eval(2, "0.8"), eval(3, "0.7"), eval(4, "0.6")); curves("stopped falling", step(1, "3.0"), eval(1, "0.5"), eval(2, "0.8"), eval(3, "0.7"), eval(4, "0.6")); curves("level", step(1, "3.0"), eval(1, "0.5"), eval(2, "0.5"), eval(3, "0.5"), eval(4, "0.4999995"))
        curves("overfitting", step(1, "3.0"), eval(1, "0.5"), step(2, "2.0"), eval(2, "0.6"), step(3, "1.5"), eval(3, "0.7"), eval(4, "0.8"), step(9, "9.0")); curves("rising, and the training too", step(1, "1.0"), eval(1, "0.5"), eval(2, "0.6"), eval(3, "0.7"), step(4, "2.0"), eval(4, "0.8")); curves("one step within", step(1, "1.0"), eval(1, "0.5"), eval(2, "0.6"), eval(3, "0.7"), eval(4, "0.8"), step(5, "0.5"))
        curves("two heads worse", step(1, "3.0"), eval(1, "0.5", ",\"val_policy_top1\":\"NaN\",\"val_value_mae\":{\"negates\":0.3,\"bodies\":0.9},\"val_value_baseline_mae\":{\"negates\":0.2,\"bodies\":0.1}")); curves("one that is no number, and three after", step(1, "3.0"), eval(1, "0.5"), eval(2, "NaN"), eval(3, "0.6"), eval(4, "0.7"))
        curves("falling by little", step(1, "3.0"), eval(1, "0.5"), eval(2, "0.499"), eval(3, "0.498"), eval(4, "0.497")); curves("as many as are looked at", step(1, "3.0"), eval(1, "0.5"), eval(2, "0.6"), eval(3, "0.7"))
        curves("rising but once", step(1, "3.0"), eval(1, "0.5"), step(2, "2.0"), eval(2, "0.6"), eval(3, "0.55"), step(4, "1.0"), eval(4, "0.8")); curves("rising, then level", step(1, "3.0"), eval(1, "0.5"), step(2, "2.0"), eval(2, "0.6"), eval(3, "0.7"), step(4, "1.0"), eval(4, "0.7")); curves("rising, the training level", step(1, "3.0"), eval(1, "0.5"), eval(2, "0.6"), eval(3, "0.7"), step(4, "3.0"), eval(4, "0.8"))
        curves("rising, with a step at each end", step(1, "3.0"), eval(1, "0.5"), eval(2, "0.6"), eval(3, "0.7"), step(4, "2.0"), eval(4, "0.8")); curves("falling, and the training with it", step(1, "3.0"), eval(1, "0.9"), eval(2, "0.8"), eval(3, "0.7"), step(4, "2.0"), eval(4, "0.6")); curves("a number that is none among them", step(1, "1.0"), eval(1, "0.5"), eval(2, "NaN"), eval(3, "0.4"), eval(4, "0.3"))
        curves("gone bad", step(1, "NaN"), eval(1, "0.5")); curves("gone bad on held-out hands", step(1, "1.0"), eval(1, "Infinity")); curves("failed", step(1, "1.0"), "{\"event\":\"error\",\"message\":\"out of memory\"}"); curves("done", step(1, "1.0"), "{\"event\":\"done\",\"checkpoint\":\"c\"}")
        for ((i, r) in ParityStir.made("curves", 2) { _, r -> listOf(r) }.withIndex()) curves("drawn $i", *Array(3 + r.below(10)) { n -> if (r.below(2) == 0) step(n, if (r.below(30) == 0) "NaN" else "${r.below(40) / 10.0}") else eval(n, "${r.below(20) / 10.0}") })

        val gib = 1L shl 30
        val probes = listOf(HardwareProbe(), HardwareProbe("cpu", cpuCores = 8)) + listOf("cuda", "rocm", "mps", "xpu").flatMap { d -> listOf(0L, 6 * gib - 1, 6 * gib, 12 * gib - 1, 12 * gib, 20 * gib - 1, 20 * gib, 32 * gib - 1, 32 * gib, 64 * gib - 1, 64 * gib).map { HardwareProbe(d, if (it > 12 * gib) "Card $d" else " ", it, 16, "2.5", if (it == 12 * gib) 20.0 else 0.0) } } + HardwareProbe("cuda", "Twelve", 12 * gib, 8) + HardwareProbe("cuda", "Quick", 24 * gib, 1, " ", 20.01) + HardwareProbe("mps", "Slow", -5, 2, "", 5.0) + HardwareProbe("cuda", "Odd", 8 * gib, 3, "", Double.NaN)
        a.ask("a machine's plan", "plans", "probes" to probes.map { loose.encodeToString(HardwareProbe.serializer(), it) }) { probes.map { p -> listOf(HardwarePlan.of(p), HardwarePlan.of(p, 3), HardwarePlan.of(p, Int.MIN_VALUE)).map { Json.encodeToString(HardwarePlan.serializer(), it) } + listOf(TrainWords.probe(p), TrainWords.plan(HardwarePlan.of(p)), p.gpu) } }
        val said = listOf("{\"device\":\"cuda\",\"device_name\":\"Card\",\"memory_bytes\":17179869184,\"cpu_cores\":16,\"torch\":\"2.5\",\"steps_per_s\":80.25,\"later\":1}", " {}\n", "{\"memory_bytes\":1.5}", "x")
        for (t in said + ParityStir.documents("probes", said.take(2))) a.ask("a probe read", "probe", "text" to t) { HardwareProbe.parse(t)?.let { Json.encodeToString(HardwareProbe.serializer(), it) } }
        val mine = HardwarePlan(ModelTier.M, 32, 1, 5, true, "mine", true)
        val prefs = listOf(MapperTrainPrefs(), MapperTrainPrefs(plan = mine), MapperTrainPrefs(plan = mine.copy(personal = false), probe = probes[4]), MapperTrainPrefs(probe = probes[4]))
        a.ask("the plan in force", "force", "prefs" to prefs.map { Json.encodeToString(MapperTrainPrefs.serializer(), it) }) { prefs.map { p -> p.plan(6).let { listOf(Json.encodeToString(HardwarePlan.serializer(), it), TrainWords.plan(it)) } } + listOf(mine.next(HardwarePlan.of(probes[4])), HardwarePlan().next(mine)).map { Json.encodeToString(HardwarePlan.serializer(), it) } }
        val printed = listOf("{\"torch\":true,\"numpy\":false,\"onnx\":\"true\"}", "warning\n{\"torch\":true,\"numpy\":true,\"onnx\":true,\"onnxruntime\":true}\n\n", "", "x", "[]", "{}", "{\"torch\":1}\r\n ")
        for (t in printed + ParityStir.documents("module checks", listOf(printed[0]))) a.ask("the modules missing", "missing", "text" to t) { TrainWords.missingOf(t)?.let { listOf(it, TrainWords.missing(it)) } }

        val record = GateRecord(2, 1, false, 20, 12, 8, 0.0423, 0.025, 0.6, 0.44, 0.74, 70.4, -41.6, 181.5, 0, emptyList(), 0.51234, 0.4, mapOf("negates" to 0.3, "bodies" to 1.25), mapOf("negates" to 0.25), 40, 20_000, 2, "Its edge is not clear yet.", 5)
        val records = listOf(record, record.copy(candidate = 3, against = 0, promote = true, p = 0.0001, bar = 0.05, regressed = 2, valueError = emptyMap(), elo = -0.4, budget = 0), record.copy(p = Double.NaN, elo = Double.NaN, recall = Double.NaN, bar = 0.0, againstError = emptyMap(), budget = 1_234_567), record.copy(p = 0.005, elo = 0.0, regressed = 1))
        a.ask("verdicts in words", "gate", "records" to records.map { loose.encodeToString(GateRecord.serializer(), it) }) { records.map(TrainWords::gate) }
        val v = { n: Int, rated: Rated?, promoted: Boolean -> NetVersion(n, tier = if (n == 2) " " else "S", round = n, rated = rated, promoted = promoted) }
        val ladders = listOf(TrainLadder(), TrainLadder(versions = listOf(v(1, null, false))), TrainLadder(versions = listOf(v(3, Rated(3, 1012.5, 990.4, 1035.5, 1), false), v(1, Rated(1, 1010.0, 1000.0, 1020.0, 0), true), v(2, Rated(2, 999.5, 1.0, 2.0), true)), inUse = 1, attempts = 1, gates = List(8) { i -> records[i % 3].copy(candidate = i) }), TrainLadder(versions = listOf(v(1, null, false)), inUse = 1, attempts = 3, gates = records))
        val set = GateSet(budget = 1500, hands = listOf(GateDeal(MapDeal(listOf(1)), bare = 0.5), GateDeal(MapDeal(listOf(2), false), bare = 0.25), GateDeal(MapDeal(listOf(1)), bare = 0.1)))
        val sets = listOf(null, set, GateSet(), set.copy(hands = listOf(GateDeal(MapDeal(listOf(1)), bare = Double.NaN))))
        a.ask("the ladder and the held-out hands in words", "ladders", "ladders" to ladders.map { it.encode() }, "sets" to sets.map { it?.encode() }) { ladders.map { l -> listOf(TrainWords.ladder(l), sets.map { TrainWords.heldOut(l, it) }) } }
    }

    // ---- Kits, decks and a network made up -----------------------------------------------------------------------------

    private val small = setOf(FxRef.SCOUT, FxRef.CALL, FxRef.LAMP, FxRef.BRIDGE)
    private val withheld = FxRef.cards.map { it.id.value }.filter { it !in small }.sorted()

    private fun kit(of: Set<Int> = small): GoldfishKit {
        val scripts = FxRef.cards.mapNotNull { c -> runCatching { FxRef.script(c.id.value) }.getOrNull() }.filter { it.card in of }
        return GoldfishKit.of(FxTrust(scripts.associate { s -> s.card to FxEntry(s.card, compiled = FxRead.Script(s), report = FxReport(s.card, emptyList())) }, canonical = FxRef.facts::canonical), FxRef.cards)
    }

    private fun bench(id: String) = Bench.deck(id)!!.let { GoldfishDeck(it.main, it.extra, id = it.id, fingerprint = "print-${it.id}") }
    private fun said(d: GoldfishDeck) = mapOf("main" to d.main, "extra" to d.extra, "id" to d.id, "fingerprint" to d.fingerprint)

    /** A network made up: a move's logit from its row and its version, one value for every head but for a step a head. */
    private class Net(override val version: Int, override val vocabHash: String, override val heads: List<String>, val value: Double, val log: MutableList<String>) : PriorNet {
        override val headMean = heads.map { 1.0 }
        override fun run(batch: NetBatch): NetOut {
            if (batch.size > 1) log += "net $version asked of ${batch.size}, ${batch.tokenCount} tokens and ${batch.moveCount} moves"
            val policy = FloatArray(batch.size * batch.moveCount) { i -> if (!batch.moveMask[i]) -1e9f else (((0 until 4).sumOf { k -> batch.moves[i * 4 + k] * (k * 6 + version * 3 + 5) } * (1 + batch.step[i / batch.moveCount].toLong())) % 11).toFloat() }
            return NetOut(policy, FloatArray(batch.size * heads.size) { (value + (it % heads.size) * 0.125).toFloat() })
        }
        override fun close() { log += "net $version closed" }
    }

    // ---- train-prior ---------------------------------------------------------------------------------------------------

    private fun prior() = lane("train-prior", "MapperVocab, TrainingExport, train.NetInput and train.NetPrior") { a ->
        val main = listOf(900000003, 900000001, 900000003, 900000002)
        val previous = listOf(emptyList(), listOf(900000009, 900000001, 900000009), main)
        a.ask("a vocabulary, only ever added to", "vocab", "cards" to main, "previous" to previous, "asked" to listOf(null, 0, 900000001, 900000002, 900000009, 7)) {
            previous.map { p -> MapperVocab.of(main, p).let { v -> listOf(v.cards, v.json(), v.hash(), listOf(null, 0, 900000001, 900000002, 900000009, 7).map(v::of)) } } + listOf(MapperVocab.PAD, MapperVocab.UNKNOWN, TrainingExport.VERSION, TrainingExport.MOST_RECORDS)
        }
        val vocabs = listOf(MapperVocab.of(main).json(), "{\"cards\":[0,-1,\" 7 \",8]}", "{\"cards\":[0]}", "{\"cards\":[0,-1,1.5]}", "{\"cards\":[0,-1,null]}", "{\"cards\":3}", "{}", "x", "[]")
        val heads = listOf(TrainingExport.heads(), "{\"traits\":[\"a\",null,7]}", "{\"traits\":[[]]}", "{\"traits\":{}}", "{}")
        for (t in vocabs + ParityStir.documents("vocabularies", vocabs.take(2))) a.ask("a vocabulary read", "readVocab", "text" to t) { MapperVocab.read(t) }
        for (t in heads + ParityStir.documents("value heads", heads.take(2))) a.ask("the heads read", "readHeads", "text" to t) { TrainingExport.readHeads(t) }
        a.ask("heads, only ever added to", "heads") { listOf(TrainingExport.grownHeads(listOf("a", "b", "a", "c"), listOf("c", "x", "c")), TrainingExport.grownHeads(listOf("a", "b")), TrainingExport.heads(listOf("a\"", "b")), TrainingExport.heads()) }

        val rows = { n: Int, zone: Int -> List(n) { listOf(2 + it, zone, 0, 0, 0) } }
        val long = listOf(rows(100, 1) + rows(40, 0), rows(10, 1), rows(128, 1) + rows(1, 3), rows(60, 0) + rows(100, 1) + rows(60, 5), rows(129, 0), rows(60, 1) + rows(68, 0))
        a.ask("tokens cut as the trainer cuts them", "cut", "of" to long) { long.map(NetInput::cut) }
        fun position(tokens: List<List<Int>>, moves: List<List<Int>>, step: Int) = listOf(tokens, moves, step)
        val positions = listOf(listOf(position(listOf(listOf(2, 0, 0, 1, 0), listOf(3, 5, 0, 1, 1)), listOf(listOf(0, 2, 1, 0)), 3), position(emptyList(), listOf(listOf(4, 0, 0, 0), listOf(1, 3, 0, 0)), 0)), emptyList(), listOf(position(emptyList(), emptyList(), 16777217)))
        a.ask("positions padded into a batch", "batch", "of" to positions) {
            positions.map { of -> NetInput.batch(of.map { @Suppress("UNCHECKED_CAST") NetPosition((it[0] as List<List<Int>>).map { r -> r.toIntArray() }, (it[1] as List<List<Int>>).map { r -> r.toIntArray() }, it[2] as Int) }).let { b -> listOf(b.size, b.tokenCount, b.moveCount, b.tokens.toList(), b.tokenMask.toList(), b.step.map { it.toDouble() }, b.moves.toList(), b.moveMask.toList()) } }
        }
        val logits = listOf(listOf(1.0, 3.0, 2.0) to 3, listOf(1.0, 1.0, 2.0, 1.0) to 4, listOf(0.0, -0.0, Double.NaN, Double.NEGATIVE_INFINITY, -1.0) to 5, listOf(1.0, 2.0) to 5, List(70) { (it * 7 % 13).toDouble() } to 70, listOf(1.0, 2.0, 3.0) to 2, emptyList<Double>() to 0)
        a.ask("moves ranked by their logits", "rank", "of" to logits.map { it.toList() }) { logits.map { (p, n) -> NetPrior.rank(FloatArray(p.size) { p[it].toFloat() }, n).toList() } }

        val kit = kit()
        val deck = bench("scouts")
        val vocab = MapperVocab.of((deck.main + deck.extra).map(kit::canonical))
        val r = FxRef
        val deals = listOf(MapDeal(listOf(r.SCOUT), true, 3L, listOf(r.BEACON, r.KNIGHT)), MapDeal(listOf(r.CALL, r.LAMP), true, 5L, listOf(r.WARD)), MapDeal(listOf(r.SCOUT, r.LAMP), false, 7L))
        for ((i, d) in deals.withIndex()) for ((budget, most, net) in listOf(Triple(3_000, 12, 0), Triple(60, 12, 0), Triple(3_000, 4, 2))) {
            a.ask("the records of a map ${i + 1}, at $budget${if (net > 0) " by a network" else ""}", "records", "withheld" to withheld, "deck" to said(deck), "deal" to said(d), "budget" to budget, "most" to most, "net" to net) {
                val log = ArrayList<String>()
                val plan = Mapper.Plan(MapperSetup(deck, true, 1, 1L, budget), kit).maps
                val t = d.table(plan.main, plan.extra, kit)
                val prior = if (net == 0) null else NetPrior(Net(net, vocab.hash(), BoardTraits.HEADS, 0.5, log), vocab, 8)
                val m = if (prior == null) MapSearch(kit, budget, plan.depth, ordered = plan.ordered, zonesMatter = plan.zones, trace = true, traceMost = most).map(t, d.fodderUids(t)) else MapSearch(kit, budget, plan.depth, ordered = plan.ordered, zonesMatter = plan.zones, prior = prior, trace = true, traceMost = most).map(t, d.fodderUids(t))
                val seat = FxEngine.next(t)
                val moves = MapMoves.distinct(t, seat, FxRules.open(t), plan.ordered)
                val start = NetInput.encode(t, seat, 2, moves, vocab)
                listOf(TrainingExport.records(d, m, vocab, BoardTraits.HEADS + "through:x", prior?.fingerprint ?: "none", most), m.moves, m.complete, start.tokens.map { it.toList() }, start.moves.map { it.toList() }, start.step, prior?.let { p -> listOf(moves, moves.reversed(), moves).map { of -> p.order(t, seat, of, 2).map { x -> TrainingExport.move(t, x, vocab).toList() } } + (NetPrior(Net(net, vocab.hash(), BoardTraits.HEADS, 0.5, log), vocab, 1).let { one -> listOf(0, 1, 2, 0).map { at -> one.order(t, seat, moves, at).map { x -> TrainingExport.move(t, x, vocab).toList() } } }) })
            }
        }
        // Hands whose maps hold boards that others beat: what the moves are worth is counted by the ones nothing beats.
        val giants = bench("giants")
        val every = kit(FxRef.cards.map { it.id.value }.toSet())
        val whole = Mapper.Plan(MapperSetup(giants, true, 24, GateSet.GATE_SEED, 260), every)
        val all = MapperVocab.of((giants.main + giants.extra).map(every::canonical))
        fun mapped(d: MapDeal) = whole.maps.let { m -> val t = d.table(m.main, m.extra, every); t to MapSearch(every, 260, m.depth, ordered = m.ordered, zonesMatter = m.zones, trace = true, traceMost = 5).map(t, d.fodderUids(t)) }
        for ((i, d) in whole.deals.filter { mapped(it).second.complete }.distinctBy(HeldOut::key).take(3).withIndex()) a.ask("the records of a hand of giants ${i + 1}", "records", "withheld" to emptyList<Int>(), "deck" to said(giants), "deal" to said(d), "budget" to 260, "most" to 5, "net" to 0) {
            val (t, m) = mapped(d)
            val seat = FxEngine.next(t)
            val start = NetInput.encode(t, seat, 2, MapMoves.distinct(t, seat, FxRules.open(t), whole.maps.ordered), all)
            listOf(TrainingExport.records(d, m, all, BoardTraits.HEADS + "through:x", "none", 5), m.moves, m.complete, start.tokens.map { it.toList() }, start.moves.map { it.toList() }, start.step, null)
        }
        // A card in every place there is, on either side, which a map of these decks comes to too seldom.
        val placed = deals[0].let { d -> Mapper.Plan(MapperSetup(deck, true, 1, 1L, 60), kit).maps.let { d.table(it.main, it.extra, kit) } }
        val uids = placed.state.cards.values.filter { it.owner == 0 }.map { it.uid }
        val places = listOf(
            Place.Zone(0, ZoneKind.MONSTER, 1) to CardPosition.FACE_UP_ATK, Place.Zone(0, ZoneKind.MONSTER, 2) to CardPosition.FACE_DOWN_DEF, Place.Zone(1, ZoneKind.MONSTER, 3) to CardPosition.FACE_UP_DEF, Place.Zone(0, ZoneKind.SPELL, 0) to null, Place.Zone(1, ZoneKind.SPELL, 4) to null, Place.Zone(0, ZoneKind.FIELD) to null,
            Place.Zone(1, ZoneKind.FIELD) to null, Place.Zone(0, ZoneKind.EMZ, 0) to CardPosition.FACE_UP_ATK, Place.Pile(0, PileKind.GY) to null, Place.Pile(0, PileKind.BANISHED) to null, Place.Pile(0, PileKind.HAND) to null, Place.Pile(0, PileKind.DECK) to null, Place.Under(uids[0]) to null, Place.Under(uids[2]) to null, Place.Void to null,
        )
        val put = places.mapIndexed { i, (at, pos) -> DuelAction.Move(uids[i], at, pos) as DuelAction }
        a.ask("a card in every place, as the trainer reads it", "placed", "withheld" to withheld, "deck" to said(deck), "deal" to said(deals[0]), "actions" to put.map { Json.encodeToString(DuelAction.serializer(), it) }) {
            val steps = put.runningFold(placed.state) { s, act -> DuelRules.applyAll(s, listOf(act), 0).first ?: s }
            steps.map { s -> listOf(0, 1).map { seat -> TrainingExport.tokens(placed.copy(state = s), seat, vocab).map { it.toList() } } }
        }
        // Every kind of move there is, and what stands in every place, on the bench's own decks with every card written.
        for (id in listOf("scouts", "giants", "rites")) a.ask("every table a map of $id meets, as it is read", "tables", "deck" to said(bench(id)), "budget" to 120) {
            val all = GoldfishKit.of(FxTrust(FxRef.cards.mapNotNull { c -> runCatching { FxRef.script(c.id.value) }.getOrNull() }.associate { s -> s.card to FxEntry(s.card, compiled = FxRead.Script(s), report = FxReport(s.card, emptyList())) }, canonical = FxRef.facts::canonical), FxRef.cards)
            val d = bench(id)
            val v = MapperVocab.of(d.main.map(all::canonical))
            val plan = Mapper.Plan(MapperSetup(d, true, 3, 11L, 120), all)
            plan.deals.map { deal ->
                val t = deal.table(plan.main, plan.extra, all)
                val m = MapSearch(all, 120, 60, ordered = plan.maps.ordered, zonesMatter = plan.maps.zones, trace = true, traceMost = 300).map(t, deal.fodderUids(t))
                m.nodes.map { n -> Sha256.hex(TrainingExport.tokens(n.table, n.seat, v).toString() + n.moves.map { TrainingExport.move(n.table, it, v) }).take(12) }
            }
        }
        val vocabHash = vocab.hash()
        a.ask("a network that may not order these maps", "refusal", "hash" to vocabHash) {
            fun net(hash: String, heads: List<String>) = Net(4, hash, heads, 0.0, ArrayList())
            listOf(NetPrior.refusal(net(vocabHash, listOf("a")), vocabHash, listOf("a")), NetPrior.refusal(net("other", listOf("a")), vocabHash, listOf("a")), NetPrior.refusal(net(vocabHash, listOf("a", "b")), vocabHash, listOf("b", "a")), NetPrior.fingerprint(net("h", emptyList())), runCatching { NetPrior(net("other", emptyList()), vocab) }.exceptionOrNull()?.message)
        }
    }

    // ---- train-loop ----------------------------------------------------------------------------------------------------

    /** A folder that says every write, and that can be closed in the middle: what is on the disk is what stood after write [killed]. */
    private class Folder(val changed: MutableMap<String, String?>, val said: (String) -> Unit) : TrainStore {
        var killed = 0
        var writes = 0
        var disk: Map<String, String>? = null
        private fun wrote() { if (++writes == killed) disk = LinkedHashMap(files) }
        val files = LinkedHashMap<String, String>()
        override fun read(rel: String): String? = files[rel]
        override fun write(rel: String, text: String) { files[rel] = text; changed[rel] = text; said("write $rel" + if (rel == TrainLoop.LADDER) "" else " ${Sha256.hex(text).take(8)}"); wrote() }
        override fun delete(rel: String) { files.keys.filter { it == rel || it.startsWith("$rel/") }.forEach { files.remove(it); changed[it] = null; said("delete $it") } }
        override fun list(rel: String): List<String> = files.keys.filter { it.startsWith("$rel/") }.map { it.removePrefix("$rel/").substringBefore('/') }.distinct()
        override fun path(rel: String): String = "/made/$rel"
    }

    /** A script's steps, asked one after another of one deck's training. */
    private fun script(name: String, a: Asking, steps: List<List<Any?>>, sizes: TrainSizes = SIZES, confirmed: List<Confirmed> = emptyList(), start: Map<String, String> = emptyMap(), of: Set<Int> = setOf(FxRef.CALL)) {
        // One card written, so that a map ends soon: what the loop does is asked here, and what the engine finds elsewhere.
        val kit = kit(of)
        a.ask(
            name, "script", "withheld" to FxRef.cards.map { it.id.value }.filter { it !in of }.sorted(), "decks" to DECKS.mapValues { said(it.value) }, "steps" to steps, "start" to start.toList(),
            "sizes" to listOf(sizes.hands, sizes.budget, sizes.recordsPerMap, sizes.recordsPerRound, sizes.window, sizes.gateHands, sizes.gateBudget, sizes.exhaustive), "confirmed" to confirmed.map { listOf(said(it.deal), it.key, it.words) },
        ) {
            val changed = LinkedHashMap<String, String?>()
            var log = ArrayList<String>()
            val folder = Folder(changed) { log += it }.also { it.files.putAll(start) }
            var deck = DECKS.getValue("scouts")
            var lines = DONE
            var exported = EXPORTED
            var load = "ok"
            var value = 0.5
            var tick = 0L
            var workers = 1
            val helper = object : TrainHelper {
                override suspend fun train(data: String, out: String, tier: ModelTier, config: TrainConfig, resume: Boolean, stop: () -> Boolean, event: (TrainEvent) -> Unit): TrainEvent? {
                    log += "train $data $out ${tier.name} $resume ${folder.read("${out.removePrefix("/made/")}/checkpoint.pt")} ${config.json()}"
                    folder.write("${out.removePrefix("/made/")}/checkpoint.pt", "weights")
                    val said = lines.map(TrainEvent::parse).onEach(event)
                    return said.lastOrNull { it is TrainEvent.Done || it is TrainEvent.Failed }
                }
                override suspend fun export(checkpoint: String, out: String): Exported {
                    log += "export $checkpoint $out"
                    folder.write(out.removePrefix("/made/"), "onnx")
                    val hash = Sha256.hex(folder.read(TrainLoop.VOCAB).orEmpty()).take(16)
                    return Exported.parse(exported.replace("HASH", hash).replace("HEADS", TrainingExport.readHeads(folder.read(TrainLoop.HEADS).orEmpty()).orEmpty().joinToString(",")))
                }
            }
            val loader = NetLoader { at, v ->
                log += "load $at $v"
                val how = if (load.startsWith("old ")) (if (v == 1) load.drop(4) else "ok") else load
                when (how) {
                    "ok" -> Result.success(Net(v, Sha256.hex(folder.read(TrainLoop.VOCAB).orEmpty()).take(16), TrainingExport.readHeads(folder.read(TrainLoop.HEADS).orEmpty()).orEmpty(), value, log))
                    "other" -> Result.success(Net(v, "other", emptyList(), value, log))
                    "silent" -> Result.failure(IllegalStateException())
                    else -> Result.failure(IllegalStateException(how))
                }
            }
            steps.map { s ->
                changed.clear()
                log = ArrayList()
                // The network's own log is the list it was made with, so a step's is the step's.
                val plan = HardwarePlan(ModelTier.M, batch = 96, workers = workers, minutes = 7)
                folder.writes = 0; folder.disk = null; folder.killed = if (s[0] == "killed") s[1] as Int else 0
                var told = 0
                var halt = false
                val until = s.getOrNull(1)
                val l = TrainLoop(deck, kit, folder, helper, loader, plan, sizes, confirmed, { ++tick }) { p ->
                    told++
                    val line = "told ${p.phase} ${p.done}/${p.total} ${p.words}${p.event?.let { " " + said(event(it)) } ?: ""}"
                    synchronized(changed) { log += line }
                    if (until is Int && s[0] == "round" && told == until) halt = true
                }
                val stop = { halt || (until is String && folder.read(TrainLoop.STATE)?.let(TrainState::decode)?.phase == until) }
                val end: Any? = when (s[0]) {
                    "round" -> runBlocking { l.round(stop) }
                    // The app closed after a write: the round goes on, and nothing it does from there is on the disk.
                    "killed" -> runBlocking { l.round(stop) }
                    "workers" -> { workers = s[1] as Int; null }
                    // The ladder as a build before, or another run, could have left it: a measure short of a hand, or of a head.
                    // Or a measure of another hand in one's place.
                    "renamed" -> { l.ladder()!!.let { x -> folder.write(TrainLoop.LADDER, x.copy(versions = x.versions.map { v -> v.copy(recall = v.recall.entries.withIndex().associate { (i, e) -> (if (i == 0) "x" else e.key) to e.value }) }).encode()) }; null }
                    "short" -> { l.ladder()!!.let { x -> folder.write(TrainLoop.LADDER, x.copy(versions = x.versions.map { v -> if (s[1] == "recall") v.copy(recall = v.recall.entries.drop(1).associate { it.key to it.value }) else v.copy(valueError = v.valueError.entries.drop(1).associate { it.key to it.value }) }).encode()) }; null }
                    "gate" -> runBlocking { l.gate(stop) }
                    "tune" -> l.tune(TrainState.decode("{\"config\":${s[1]}}")!!.config, s[2] as String)?.json()
                    "note" -> { l.note(s[1] as String, s[2] as String); null }
                    "write" -> { folder.write(s[1] as String, s[2] as String); null }
                    "delete" -> { folder.delete(s[1] as String); null }
                    "deck" -> { deck = DECKS.getValue(s[1] as String); null }
                    "trainer" -> { @Suppress("UNCHECKED_CAST") lines = s[1] as List<String>; null }
                    "export" -> { exported = s[1] as String; null }
                    "load" -> { load = s[1] as String; value = s[2] as Double; null }
                    "use" -> { folder.write(TrainLoop.LADDER, l.ladder()!!.copy(inUse = s[1] as Int).encode()); null }
                    // A set of many hands whose hand-written order found nothing, so that a network can pass at all.
                    else -> { folder.write(TrainLoop.GATE, easy(deck, kit, sizes).encode()); null }
                }
                if (workers > 1) log = inOrder(log)
                mapOf(
                    "end" to if (end is TrainLoop.Outcome) listOf(end.kind.name, end.words, end.gate?.let { near(Json.encodeToString(GateRecord.serializer(), it)) }) else end, "log" to log.toList(),
                    "files" to changed.mapValues { (k, t) -> if (t == null) null else if (k == TrainLoop.LADDER && t.startsWith("{\"v")) near(t) else if (t.length > 6_000) listOf(Sha256.hex(t).take(16), t.length) else t },
                    "state" to listOf(l.state()?.phase, l.ladder()?.inUse, l.vocab().hash(), l.heads().size),
                ).also { folder.disk?.let { d -> folder.files.clear(); folder.files.putAll(d) } }
            }
        }
    }

    /** What several workers tell as each finishes, by its count: they come in no order of their own. */
    private fun inOrder(log: List<String>): ArrayList<String> {
        fun phase(line: String) = if (line.startsWith("told ")) line.split(' ')[1] else null
        val out = ArrayList<String>()
        for (line in log) {
            val from = out.indexOfLast { phase(it) == null || phase(it) != phase(line) } + 1
            val count = { l: String -> l.split(' ')[2].substringBefore('/').toInt() }
            val at = if (phase(line) == null) out.size else (from..out.size).first { it == out.size || count(out[it]) > count(line) }
            out.add(at, line)
        }
        return out
    }

    private val SIZES = TrainSizes(hands = 12, budget = 120, recordsPerMap = 6, recordsPerRound = 20, window = 2, gateHands = 3, gateBudget = 20, exhaustive = 120)
    private val DONE = listOf("{\"event\":\"start\",\"tier\":\"M\",\"records_train\":30}", "{\"event\":\"step\",\"step\":20,\"loss\":1.5}", "{\"event\":\"done\",\"checkpoint\":\"c\"}")
    private const val EXPORTED = "{\"event\":\"exported\",\"ok\":true,\"vocab_hash\":\"HASH\",\"heads\":\"HEADS\",\"tier\":\"M\",\"bytes\":2600000}"
    private val DECKS = bench("scouts").let { d -> mapOf("scouts" to d, "changed" to d.copy(main = d.main.dropLast(1) + 900000101, fingerprint = "print-later"), "printed" to d.copy(fingerprint = "print-again"), "grown" to d.copy(main = d.main.dropLast(1) + Bench.deck("giants")!!.main.first { it !in d.main }, fingerprint = "print-grown")) }

    private fun easy(deck: GoldfishDeck, kit: GoldfishKit, sizes: TrainSizes): GateSet {
        val deals = listOf(true, false).flatMap { Mapper.Plan(MapperSetup(deck, it, 120, 77L, sizes.exhaustive), kit).deals }.distinctBy(HeldOut::key).take(30)
        val maps = Mapper.Plan(MapperSetup(deck, true, 1, 1L, sizes.exhaustive), kit).maps
        return GateSet(print = GateSet.print(deck, kit, sizes.gateHands, sizes.gateBudget, sizes.exhaustive), budget = sizes.gateBudget, hands = deals.map { d ->
            val t = d.table(maps.main, maps.extra, kit)
            val m = MapSearch(kit, sizes.gateBudget, maps.depth, ordered = maps.ordered, zonesMatter = maps.zones).map(t, d.fodderUids(t))
            GateDeal(d, m.front().sorted(), BoardTraits.HEADS.withIndex().associate { (j, h) -> h to 0.5 + j * 0.125 }, m.moves, 0.0)
        })
    }

    private fun loop() = lane("train-loop", "train.TrainLoop, TrainState, TrainLadder, GateSet.build and GateRun over a folder, a trainer and a network made up") { a ->
        val round = listOf<Any?>("round")
        // Closed between the ladder's write and the state's, once the network has passed: it stands at the gate again, and is judged against itself.
        script("a network that passed as the app closed", a, listOf(listOf("easy"), listOf("killed", 12), listOf("gate")), SIZES.copy(hands = 6, budget = 300, gateBudget = 40, exhaustive = 260), of = small)
        script("a round from nothing, and another", a, listOf(round, round, round), SIZES.copy(hands = 6, budget = 300, gateBudget = 40, exhaustive = 260), of = small)
        // The held-out hands take the longest to find, so the scripts that are not about finding them begin with them found.
        val found = mapOf(TrainLoop.GATE to runBlocking { GateSet.build(DECKS.getValue("scouts"), kit(setOf(FxRef.CALL)), SIZES.gateHands, SIZES.gateBudget, SIZES.exhaustive, 1) }!!.encode())
        for (n in listOf(1, 17)) script("a round stopped as its held-out hands are found, at what is told $n", a, listOf(listOf("round", n), round))
        for (n in listOf(1, 5, 13, 15, 16, 17, 19, 22)) script("a round stopped at what is told $n, then gone on with", a, listOf(listOf("round", n), round), start = found)
        for (n in 1..12) script("a round killed after write $n, then gone on with", a, listOf(listOf("killed", n), round), start = found)
        for (p in listOf("mapping", "training", "exporting", "gating")) script("a round stopped once $p, then gone on with", a, listOf(listOf("round", p), listOf("gate"), round, listOf("gate")), start = found)
        // One card written of all there are, so that some maps hold two boards, one or none to choose from.
        val only = FxRef.cards.map { it.id.value }.filter { it != FxRef.CALL }.sorted()
        for (hands in listOf(4, 5)) a.ask("$hands held-out hands found, and a network measured on them", "heldOut", "withheld" to only, "deck" to said(DECKS.getValue("scouts")), "hands" to hands) {
            val k = kit(setOf(FxRef.CALL))
            val deck = DECKS.getValue("scouts")
            val set = runBlocking { GateSet.build(deck, k, hands, 40, 260, 1) }!!
            val vocab = MapperVocab.of((deck.main + deck.extra).map(k::canonical))
            val run = GateRun(set, deck, k, vocab, 1)
            val net = Net(2, vocab.hash(), BoardTraits.HEADS, 0.5, ArrayList())
            val first = set.hands[0]
            val kept = listOf(Confirmed(first.deal, first.front[0], "Found"), Confirmed(first.deal, "no such", " "), Confirmed(first.deal, "nor this", "Lost"))
            val m = runBlocking { run.measure(net) }!!
            listOf(set.encode(), rows(m.recall), m.valueError.map { listOf(it.key, Near(it.value)) }, run.meanError(BoardTraits.HEADS, listOf(1.0, 0.5)).map { listOf(it.key, Near(it.value)) }, runBlocking { run.regressions(NetPrior(net, vocab), kept) })
        }
        val stopped = "{\"event\":\"done\",\"checkpoint\":\"c\",\"finished\":false,\"stopped\":true}"
        script("a trainer paused, out of minutes, failed, silent", a, listOf(listOf("trainer", listOf(stopped)), round, listOf("trainer", listOf(stopped.replace("true", "false"))), round, listOf("trainer", listOf("{\"event\":\"error\",\"message\":\"no records\"}")), round, listOf("trainer", listOf("a warning")), round, listOf("trainer", DONE), round), start = found)
        script("an export that fails, and one of another run", a, listOf(listOf("export", "Traceback"), round, listOf("export", EXPORTED.replace("HASH", "0123456789abcdef")), round, listOf("export", EXPORTED.replace("HEADS", "negates")), round, listOf("export", EXPORTED), round), start = found)
        script("a network that does not load", a, listOf(listOf("load", "no runtime here", 0.5), round, listOf("load", "silent", 0.5), listOf("gate"), listOf("load", "other", 0.5), listOf("gate"), listOf("load", "ok", 0.5), listOf("gate")), start = found)
        script("a network that passes, is used, and is judged against", a, listOf(listOf("easy"), listOf("load", "ok", 0.5), round, listOf("load", "ok", 0.25), round, round, listOf("load", "gone", 0.5), round), SIZES.copy(hands = 6, budget = 300, gateBudget = 40, exhaustive = 260), of = small)
        script("one that does not pass for its values", a, listOf(listOf("easy"), listOf("load", "ok", 3.0), round), SIZES.copy(hands = 6, budget = 300, gateBudget = 40, exhaustive = 260), of = small)
        script("a network in use measured again on a new set", a, listOf(round, listOf("use", 1), listOf("deck", "printed"), round, round, listOf("load", "other", 0.5), round))
        val used = listOf(round, listOf("use", 1))
        script("a network in use that is refused, the new one not", a, used + listOf(listOf("load", "old other", 0.5), round, listOf("load", "old gone", 0.5), round), start = found)
        script("a network in use whose measure is short of a hand", a, used + listOf(listOf("short", "recall"), round), start = found)
        script("a network in use whose measure is short of a head", a, used + listOf(listOf("short", "values"), round), start = found)
        script("a network in use of a deck that has grown since", a, used + listOf(listOf("deck", "grown"), round), start = found)
        script("a network in use measured on another hand", a, used + listOf(listOf("renamed"), round), start = found)
        script("a network in use, short of a hand and refused", a, used + listOf(listOf("short", "recall"), listOf("load", "old other", 0.5), round), start = found)
        script("a network in use, short of a hand and gone", a, used + listOf(listOf("short", "recall"), listOf("load", "old gone", 0.5), round), start = found)
        script("a network in use that predicts fewer heads", a, used + listOf(listOf("write", "run/heads.json", "{\"traits\":[\"old\"]}"), round), start = found)
        script("a checkpoint of another run in the round's folder", a, listOf(round), start = found + ("rounds/1/checkpoint.pt" to "old"))
        script("more records than a round keeps", a, listOf(round), SIZES.copy(recordsPerRound = 1), start = found)
        script("held-out hands a later build found", a, listOf(round), start = found.mapValues { it.value.replace("\"version\":1", "\"version\":2") })
        script("held-out hands found by more workers", a, listOf(listOf("workers", 6), listOf("round", "training")))
        script("heads added while a network waits", a, listOf(listOf("round", "gating"), listOf("write", "run/heads.json", "{\"traits\":[\"old\"]}"), listOf("gate")), start = found)
        script("a network in use that no longer loads", a, listOf(round, listOf("use", 1), listOf("load", "silent", 0.5), round, listOf("load", "ok", 0.5), round), start = found)
        script("a deck changed while a network waits", a, listOf(listOf("round", "gating"), listOf("deck", "changed"), listOf("gate"), round))
        script("a deck with a card the network never saw", a, listOf(listOf("round", "gating"), listOf("deck", "grown"), listOf("gate"), listOf("gate")), start = found)
        script("files a newer build wrote", a, listOf(listOf("write", "ladder.json", "{not json"), round, listOf("gate"), listOf("delete", "ladder.json"), listOf("write", "loop.json", "[]"), round, listOf("gate"), listOf("tune", "{}", "ai"), listOf("note", "ai", "x")))
        script("settings and notes", a, listOf(listOf("tune", "{\"lr\":5.0,\"epochs\":999,\"valueWeight\":NaN}", "ai"), listOf("note", "person", "Looked"), listOf("tune", "{\"seed\":7,\"batch\":16}", "person"), round), start = found)
        script("a candidate that is not on the ladder", a, listOf(listOf("write", "loop.json", "{\"version\":1,\"phase\":\"gating\",\"candidate\":4}"), listOf("gate"), listOf("write", "loop.json", "{\"phase\":\"resting\"}"), round, listOf("gate")), start = found)
        script("no map finished", a, listOf(round, round), SIZES.copy(budget = 1))
        script("no gate hand at all", a, listOf(round), SIZES.copy(exhaustive = 1))
        val log = List(200) { "{\"at\":$it,\"what\":\"n$it\"}" }.joinToString(",")
        script("a log that is full", a, listOf(listOf("note", "ai", "one more")), start = mapOf("loop.json" to "{\"log\":[$log]}"))
        script("a run whose files were added to", a, listOf(round), start = mapOf("run/vocab.json" to "{\"version\":1,\"cards\":[0,-1,900000090,900000004]}", "run/heads.json" to "{\"traits\":[\"old\",\"negates\"]}", "run/records-0.jsonl" to "x", "run/records--1.jsonl" to "x", "run/records-1.jsonl" to "x", "run/records-99999999999.jsonl" to "x", "run/records-.jsonl" to "x", "run/records-+1.jsonl" to "x", "run/other.txt" to "x"))
        val kept = MapDeal(listOf(FxRef.SCOUT), true, 3L)
        val reached = DECKS.getValue("scouts").let { d -> val k = kit(setOf(FxRef.CALL)); val maps = Mapper.Plan(MapperSetup(d, true, 1, 1L, SIZES.exhaustive), k).maps; val t = kept.table(maps.main, maps.extra, k); MapSearch(k, SIZES.exhaustive, maps.depth, ordered = maps.ordered, zonesMatter = maps.zones).map(t, kept.fodderUids(t)).ends.map { it.key }.sorted() }
        script("boards the person kept, and no longer found", a, listOf(round), confirmed = listOf(Confirmed(kept, "no such board", "The Fox board"), Confirmed(kept, "nor this", " ")), start = found)
        script("boards the person kept, some of them found", a, listOf(round), confirmed = reached.mapIndexed { i, k -> Confirmed(kept, k, "Board $i") }, start = found)
        val states = listOf("{}", "{\"version\":1,\"deckId\":\"d\",\"round\":3,\"phase\":\"training\",\"candidate\":3,\"trained\":true,\"records\":40,\"config\":{\"lr\":0.001,\"seed\":4},\"said\":\"Mapped.\",\"log\":[{\"at\":5,\"by\":\"ai\",\"what\":\"x\"},{}],\"at\":9}", "{\"config\":{\"lr\":NaN}}", "{\"log\":[3]}", "x", "{\"later\":[],\"version\":7}")
        for (t in states + ParityStir.documents("training states", states.take(2))) a.ask("a state read and written", "stateFile", "text" to t) { TrainState.decode(t)?.encode() }
        a.ask("the loop's names", "names") {
            listOf(
                listOf("idle", "mapping", "training", "exporting", "gating", "x").map(TrainState::words), listOf(1, 2, -1).map { listOf(TrainLoop.records(it), TrainLoop.roundDir(it), TrainLoop.net(it), TrainLoop.roundSeed(it)) }, (1..1000).none { TrainLoop.roundSeed(it) == GateSet.GATE_SEED }, TrainSizes().toString(),
                listOf(TrainLoop.STATE, TrainLoop.LADDER, TrainLoop.GATE, TrainLoop.RUN, TrainLoop.VOCAB, TrainLoop.HEADS, TrainLoop.ROUNDS, TrainLoop.NETS, TrainLoop.CHECKPOINT, TrainLoop.GATE_BUILD, TrainState.PERSON, TrainState.AI, TrainState.LOOP), listOf(TrainLoop.NO_PRIOR_EVERY, TrainState.LOG, TrainState.VERSION, NetPrior.SLOTS, NetInput.MAX_TOKENS, NetInput.MAX_MOVES),
            )
        }
    }

    // ---- mapper-files --------------------------------------------------------------------------------------------------

    private fun files() = lane("mapper-files", "MapperPaths, StarterRun, MapperPresets and compare.CompareWords") { a ->
        val ids = listOf("d1", "a b/c", "", " ", "\u00e9", "x".repeat(90))
        a.ask("a deck's mapper files", "names", "of" to ids) { ids.map { listOf(MapperPaths.deck(it), MapperPaths.library(it, true), MapperPaths.library(it, false), MapperPaths.run(it, true), MapperPaths.run(it, false), MapperPaths.starters(it, true), MapperPaths.starters(it, false), MapperPaths.presets(it), MapperPaths.suite(it)) } + listOf(MapperPaths.DIR, MapperPaths.TRAIN) }
        val rels = listOf("mapper/d/library.json", "mapper/d/train/loop.json", "mapper/d/x.txt", "mapper//x.json", "mapper/.d/x.json", "mapper/d/.x.json", "mapper/x.json", "other/d/x.json", "mapper/d/.json", "mapper/d/x.JSON", "")
        a.ask("which of them travel", "syncs", "of" to rels) { rels.map(MapperPaths::syncs) }
        val row = "{\"cards\":[900000001],\"ends\":[\"k\"],\"complete\":false,\"moves\":5,\"odds\":0.125,\"together\":[\"t\"],\"fodder\":[900000002],\"seeds\":3}"
        val runs = listOf("{}", "{\"version\":1,\"deckId\":\"d\",\"deck\":\"p1\",\"library\":\"l\",\"first\":false,\"seed\":9,\"budget\":100,\"pairs\":false,\"rows\":[$row,{}],\"moves\":7,\"ms\":3,\"at\":2,\"stopped\":true,\"keys\":0}", "{\"rows\":[{\"cards\":3}]}", "x", "{\"keys\":1,\"deck\":\"p1\",\"library\":\"l\"}")
        for (t in runs + ParityStir.documents("starter tables", runs.take(2))) a.ask("a starter table as it is kept", "starters", "text" to t) {
            StarterRun.decode(t)?.let { r -> listOf(r.encode(), r.stale("p1", "l"), r.stale("p2", "l"), r.stale("p1", "m"), r.adopted(setOf("p0", "p1"), "p9").deck, r.adopted(setOf("p1"), "").deck, r.adopted(emptySet(), "p9").deck) }
        }
        val preset = "{\"id\":\"mine\",\"name\":\"Mine\",\"filters\":[{\"head\":\"negates\",\"min\":1.0},{\"head\":\"bodies\",\"max\":3.0}],\"weights\":{\"negates\":2.0,\"bodies\":-0.5},\"uses\":[900000001],\"avoids\":[900000002],\"stale\":true,\"by\":\"ai\",\"why\":\"x\"}"
        val presets = listOf("{}", "{\"version\":1,\"presets\":[$preset,{\"id\":\"default\",\"name\":\"Own\"},{\"id\":\"two\"}],\"chosen\":\"mine\"}", "{\"presets\":[{\"filters\":[{}]}]}", "[]", "{\"presets\":[{\"id\":\"mine\"},{\"id\":\"mine\"}],\"chosen\":\"two\"}")
        for (t in presets + ParityStir.documents("presets", presets.take(2))) a.ask("the presets as they are kept", "presets", "text" to t) {
            MapperPresets.decode(t)?.let { p ->
                val added = BoardPreset("mine", "New", listOf(BoardFilter("negates", 2.0)), mapOf("negates" to 1.0))
                listOf(p.encode(), p.put(added).encode(), p.remove("mine").encode(), p.remove("none").encode(), p.all.map { it.id to it.name }, p.byId("default")?.name, p.byId("mine")?.name, p.byId("none")?.name)
            }
        }
        val pairs = listOf(Paired(), Paired(100, 25, 61, 614), Paired(100, 61, 25, 614), Paired(400, 1, 1, 600), Paired(10, 5, 7, 20, 3, 2, 1, 1), Paired(1, 0, 0, 1), Paired(100, 0, 30, 0, 1, 0, 1, 0), Paired(1000, 20, 21, 1000), Paired(500, 300, 333, 900))
        for ((i, p) in (pairs + ParityStir.made("pairs", 4) { _, r -> listOf(Paired(r.below(500), r.below(60), r.below(60), r.below(900), r.below(9), r.below(9), r.below(5), r.below(5))) }).withIndex()) {
            val guards = listOf(null, CoverageGuard.Check(emptyList(), listOf("A hand trap was cut."), Variants.Diff(mapOf(1 to 1), emptyMap())), CoverageGuard.Check(listOf(7), listOf("q"), Variants.Diff(emptyMap(), mapOf(7 to 1))), CoverageGuard.Check(listOf(7, 8), emptyList(), Variants.Diff(mapOf(8 to 1), mapOf(7 to 1))), CoverageGuard.Check(emptyList(), emptyList(), Variants.Diff(emptyMap(), emptyMap())))
            a.ask("a comparison in words ${i + 1}", "compared", "paired" to listOf(p.both, p.onlyA, p.onlyB, p.neither, p.undecidedA, p.undecidedB, p.swingA, p.swingB)) {
                guards.mapIndexed { j, g ->
                    val c = Comparison(p, emptyList(), false, j == 1, 0, 0, 0, 0, 0, 0, guard = g)
                    if (j == 0) CompareWords.all(c, "at least 1 interruption") + CompareWords.undecided(p) else CompareWords.all(c, "a board", if (j == 1) "\u00e9lan" else "") { "Card $it" }
                } + listOf(listOf(CompareWords.interval(p.interval)))
            }
        }
        val ps = listOf(0.0, 0.00099, 0.001, 0.0005, 0.0125, 0.0135, 0.5, 0.9949, 0.995, 1.0, Double.NaN)
        a.ask("a chance as a person reads it", "chances", "of" to ps) { ps.map(CompareWords::pValue) }
    }
}
