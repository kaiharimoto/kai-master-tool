package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.chessy.Takeover
import com.kaiharimoto.mastertool.core.ai.chessy.TakeoverHorn
import com.kaiharimoto.mastertool.core.audio.PetMix
import com.kaiharimoto.mastertool.core.audio.PetSound
import com.kaiharimoto.mastertool.core.audio.PetSounds
import com.kaiharimoto.mastertool.core.audio.Synth
import com.kaiharimoto.mastertool.core.audio.TakeoverSound
import com.kaiharimoto.mastertool.core.parity.ParityChessy.around
import com.kaiharimoto.mastertool.core.parity.ParityChessy.held
import com.kaiharimoto.mastertool.core.parity.ParityFace.many
import com.kaiharimoto.mastertool.core.parity.ParityFace.said
import com.kaiharimoto.mastertool.core.parity.ParityPetting.near
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.case
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.sha
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.steps
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.words
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/*
 * R7.8a, Chessy's takeover by its clock, and every sound made in code.
 *
 * A sound is held by samples along it, how many there are, the loudest and the sum of their squares, each a double `near`
 * Kotlin's, and never by a whole file. What a sample becomes in 16 bits is a whole number and is held as one, at a few
 * places: a system's own last place could turn it only where the sample stands within a part in a thousand million of a half.
 * The soundtrack's squares are held `near` for the same reason, as one sample in its million may be cut the other way.
 */
internal object ParitySounds {
    fun lanes(): List<ParityLane> = listOf(
        ParityLane("chessy-takeover", "com.kaiharimoto.mastertool.core.ai.chessy: Takeover, TakeoverHorn", takeover()),
        ParityLane("sounds", "com.kaiharimoto.mastertool.core.audio: Synth, PetSounds, PetMix", sounds()),
        ParityLane("soundtrack", "com.kaiharimoto.mastertool.core.audio.TakeoverSound", soundtrack()),
    )

    // ---- chessy-takeover ----------------------------------------------------------------------------------------------

    private fun place(p: Takeover.Place) = p.run { many(side, inset, top) }

    private fun moment(t: Float): String = Takeover.run {
        listOf(
            Takeover.Beat.at(t), breachShown(t), breach(t), breachStep(t), breachLine(t), glitch(t), knockedBack(t), tear(t), static(t), glow(t), dark(t), restored(t), restoreShown(t), restoreStep(t), cleanShare(t), patching(t), chessyShown(t), arrive(t), push(t), contained(t),
            pushing(t), frameGlitch(t), looksUp(t), facesYou(t), flicker(t), chessyMood(t), chessyTalking(t), aiFace(t), aiShown(t),
            shownLines(t).joinToString(",") { "${LINES.indexOf(it)}:${typed(it, t)}:${lineAlpha(it, t)}" }, WARNINGS.withIndex().filter { warningShown(it.value, t) }.joinToString(",") { "${it.index}:${warningGlitching(it.value, t)}" },
            HEADS.withIndex().filter { headShown(it.value, t) }.joinToString(",") { "${it.index}:${headGlitching(it.value, t)}" },
        ).joinToString("|")
    }

    private fun takeover(): List<ParityCase> = buildList {
        add(case("its numbers", "constants", expect = Takeover.run {
            said(
                "END" to END, "CALM_TO" to CALM_TO, "CHAOS_AT" to CHAOS_AT, "SNAP_AT" to SNAP_AT, "HELLO_AT" to HELLO_AT, "STAGE_IN" to STAGE_IN, "FIGHT_AT" to FIGHT_AT, "AI_ON" to AI_ON, "CHOICE_AT" to CHOICE_AT, "PATCH_SURE" to PATCH_SURE, "RESTORE_AT" to RESTORE_AT,
                "KNOCK_AT" to KNOCK_AT, "KNOCK_TO" to KNOCK_TO, "STRUGGLE_TO" to STRUGGLE_TO, "RESTORED_AT" to RESTORED_AT, "PUSH_AT" to PUSH_AT, "PUSH_TO" to PUSH_TO, "TYPE_RATE" to TYPE_RATE, "AI_TYPE_RATE" to AI_TYPE_RATE, "GLOW_HZ" to GLOW_HZ,
                "horn" to TakeoverHorn.run { JsonObject(listOf("VOLUME" to VOLUME, "PITCH_HZ" to PITCH_HZ, "SCOOP" to SCOOP, "SCOOP_S" to SCOOP_S, "SAG" to SAG, "BLAST_S" to BLAST_S, "GAP_S" to GAP_S, "CHAOS" to CHAOS, "ATTACK_S" to ATTACK_S, "RELEASE_S" to RELEASE_S, "DRIVE" to DRIVE, "SPREAD_CENTS" to SPREAD_CENTS, "PULSE" to PULSE, "SUB" to SUB, "AIR" to AIR, "BRIGHT_HZ" to BRIGHT_HZ, "LOW_HZ" to LOW_HZ, "LOW_DB" to LOW_DB, "MID_HZ" to MID_HZ, "MID_DB" to MID_DB, "HIGH_HZ" to HIGH_HZ, "HIGH_DB" to HIGH_DB, "FLUTTER_HZ" to FLUTTER_HZ, "FLUTTER_DEPTH" to FLUTTER_DEPTH, "ECHO" to ECHO).associate { (k, v) -> k to JsonPrimitive("$v") }) },
                "beats" to words(Takeover.Beat.entries.map { many(it, it.from, it.to) }), "FLASHES" to words(FLASHES.map { many(it.first, it.second) }), "PUSHES" to words(PUSHES), "sides" to many(Takeover.Place.LEFT, Takeover.Place.RIGHT, Takeover.Place.CENTRE),
                "shares" to words(listOf(true to true, true to false, false to true, false to false).map { (a, b) -> maxBoxShare(a, b) }),
            )
        }))
        add(case("what is in it", "lists", expect = Takeover.run {
            said(
                "lines" to words(LINES.zip(LINE_VOICES) { l, v -> l.run { "$at $life $mood ${place(wide)} ${place(tall)} $tilt $units $typedBy $v ${held(text)}" } }), "ai" to words(AI_LINES.map { "${it.first} ${held(it.second)}" }),
                "warnings" to words(WARNINGS.map { it.run { "$born $life $x $y $size $sign $title|$text" } }), "heads" to words(HEADS.map { it.run { many(mood, born, life, x, y, size) } }),
                "cues" to JsonPrimitive(CUES.joinToString(";") { it.run { many(at, sound, len, voice) } }),
            )
        }))
        val blasts = listOf(listOf(2f, 6f, 8.8f), listOf(0f, 0f, 3f), listOf(0f, 9f, .5f), listOf(1f, 2f, 1f), listOf(0f, 1.07f, 2.2f), listOf(3f, 4f, 3.7f))
        add(case("the horn's blasts", "blasts", "asked" to steps(blasts), expect = words(blasts.map { (a, b, c) -> TakeoverHorn.blasts(a, b, c).joinToString(";") { many(it.first, it.second) } } + TakeoverHorn.blasts().joinToString(";") { many(it.first, it.second) })))
        val coins = (0..60).flatMap { a -> listOf(0, 5, 7, 66).map { listOf(a * 37 - 200, it) } } + listOf(listOf(Int.MAX_VALUE, Int.MIN_VALUE), listOf(-1, -1), listOf(0, 0))
        add(case("its coin", "coins", "asked" to steps(coins), expect = words(coins.map { (a, b) -> Takeover.rnd(a, b) })))
        // Thirty a second, and both sides of every moment anything changes at.
        val limits = Takeover.run {
            listOf(0f, 2.4f, 3.4f, 4.1f, 4.6f, 4.8f, 5.5f, CALM_TO, CALM_TO + 1f, CHAOS_AT, SNAP_AT, SNAP_AT + .18f, SNAP_AT + .2f, SNAP_AT + .4f, SNAP_AT + .55f, HELLO_AT, HELLO_AT + .7f, STAGE_IN, STAGE_IN + .5f, FIGHT_AT, RESTORE_AT, RESTORE_AT + .3f, KNOCK_AT, KNOCK_AT + .35f, KNOCK_TO, STRUGGLE_TO, RESTORED_AT, PUSH_AT, PUSH_AT + .6f, PUSH_TO, AI_ON, AI_ON + .2f, AI_ON + .3f, AI_ON + .4f, AI_ON + 1f, AI_ON + 4.7f, END) +
                PUSHES.flatMap { listOf(it, it + .12f, it + .7f) } + LINES.flatMap { listOf(it.at, it.at + it.life - .5f, it.at + it.life, it.typedBy, it.at + 1 / 26f, it.at + 7 / 26f) } + AI_LINES.map { it.first } +
                HEADS.flatMap { listOf(it.born, it.born + it.life * .2f, it.born + it.life * .78f, it.born + it.life) } + WARNINGS.flatMap { listOf(it.born, it.born + .14f, it.born + it.life - .1f, it.born + it.life) }
        }
        val times = (0..1340).map { it * .0333f } + limits.flatMap { around(it) }
        for ((i, group) in times.chunked(400).withIndex()) add(case("by its clock ${i + 1}", "moments", "at" to words(group), expect = words(group.mapIndexed { k, t -> if (k % 40 == 11) moment(t) else sha(moment(t)) })))
    }

    // ---- sounds -------------------------------------------------------------------------------------------------------

    /** A sound by its length, its loudest, the sum of its squares and samples along it, thicker where it begins. */
    private fun heard(x: DoubleArray): JsonObject {
        val at = (List(12) { it * 5 } + List(40) { (it + 1L) * x.size / 41 }.map { it.toInt() }).filter { it < x.size }.distinct()
        return said("length" to x.size, "peak" to near(Synth.peak(x)), "squares" to near(x.fold(0.0) { s, y -> s + y * y }), "rms" to near(Synth.rms(x)), "at" to JsonPrimitive(at.joinToString(" ")), "samples" to JsonArray(at.map { near(x[it]) }))
    }

    private fun sounds(): List<ParityCase> = buildList {
        add(case("its numbers", "constants", expect = PetSounds.run {
            fun k(n: PetSounds.Nya) = n.run { many(pitch, length, start, peak, end, peakAt, tail, open, shut, mouth, jawAt, close, trill, roll, hum, nasal, hump, tilt, breath, rough, vib, purr, attack, release) }
            said(
                "numbers" to many(RATE, VARIANTS, CEILING, SCURRY_FOR, SNAP_PITCH, GIGGLE_SPACING, PetMix.MAX), "knobs" to words(listOf(NYA, MEW, TRILL, MRRP, NYAA, HMPH, GIGGLE).map(::k)), "steps" to words(GIGGLE_STEPS), "sounds" to words(PetSound.entries),
            )
        }))
        val r = SplitMix(79_900)
        val oscs = Synth.Wave.entries.flatMap { w -> listOf(55.0 to 0.0, 440.0 to .25, 9_000.0 to .9, 15_999.0 to 0.0, 0.0 to .5, 20_000.0 to .3).map { (f, p) -> listOf(w.name, "$f", "$p") } }
        add(case("an oscillator", "osc", "asked" to steps(oscs), expect = JsonArray(oscs.map { (w, f, p) -> val o = Synth.Osc(Synth.Wave.valueOf(w), 32_000, p.toDouble()); val x = DoubleArray(220) { o.next(f.toDouble()) }; JsonArray(x.filterIndexed { i, _ -> i % 11 == 0 }.map { near(it) } + near(x.sum())) })))
        val filters = listOf("low", "high", "band", "peak").flatMap { k -> listOf(100.0 to .7071, 1600.0 to .7, 5.0 to 1.0, 16_000.0 to 2.0, 7000.0 to 6.0).map { (f, q) -> listOf(k, "$f", "$q", listOf("6.0", "-9.0", "15.0")[r.below(3)]) } }
        add(case("a filter", "filter", "asked" to steps(filters), expect = JsonArray(filters.map { (k, f, q, db) ->
            val b = Synth.Biquad(32_000)
            val first = b.next(.5)
            fun set(by: Double) = when (k) { "low" -> b.lowpass(f.toDouble() * by, q.toDouble()); "high" -> b.highpass(f.toDouble() * by, q.toDouble()); "band" -> b.bandpass(f.toDouble() * by, q.toDouble()); else -> b.peaking(f.toDouble() * by, q.toDouble(), db.toDouble()) }
            set(1.0)
            // a click, then a hum through it, the filter moved halfway
            val x = DoubleArray(160) { i -> if (i == 80) set(1.5); b.next(if (i == 0) 1.0 else if (i % 16 < 8) .3 else -.3) }
            JsonArray(listOf(near(first)) + x.filterIndexed { i, _ -> i % 9 == 0 }.map { near(it) })
        })))
        val envs = listOf(-.1, 0.0, .001, .00499, .005, .0051, .1, .4, .9049, .905, 1.0).flatMap { t -> listOf(listOf(.005, .16, .9), listOf(0.0, 1.0, .5), listOf(.2, .0001, .1)).map { listOf(t) + it } }
        val s = Synth()
        add(case("an envelope", "env", "asked" to steps(envs), expect = JsonArray(envs.map { (t, a, p, d) -> near(s.env(t, a, p, d)) })))
        val lengths = listOf(0.0, 1e-9, .00001, .000046, .000047, .05, .5, 1.2, 45.8)
        add(case("how many samples", "samples", "asked" to words(lengths), expect = words(lengths.flatMap { t -> listOf(32_000, 44_100, 8_000).map { Synth(it).samples(t) } })))
        val cut = doubleArrayOf(0.0, 1.0, -1.0, 2.0, -2.0, .5, -.5, 1e-5, -1e-5, 1.5259e-5, .99999)
        add(case("cut to 16 bits", "pcm", "asked" to words(cut.toList()), expect = words(listOf(1.0, .32).map { g -> Synth.pcm16(cut, g).toList() })))
        // every sound of the takeover's, twice over from one source, as the soundtrack makes them
        for ((seed, rate) in listOf(7 to 32_000, 99 to 22_050)) {
            val made = Synth(rate, seed)
            val names = listOf("tick", "static", "static .4", "chirp", "chirp", "buzz", "buzz", "buzz .7 42 .45", "crush", "powerdown", "nya", "popup", "popup", "popup", "huh", "key", "restore", "powerup", "horn .75", "horn .1", "echo .615")
            for ((i, name) in names.withIndex()) {
                val x = when (name) {
                    "tick" -> made.tick(); "static" -> made.static(); "static .4" -> made.static(.4); "chirp" -> made.chirp(); "buzz" -> made.buzz(); "buzz .7 42 .45" -> made.buzz(.7, 42.0, .45); "crush" -> made.crush(); "powerdown" -> made.powerdown(); "nya" -> made.nya()
                    "popup" -> made.popup(); "huh" -> made.huh(); "key" -> made.key(); "restore" -> made.restore(); "powerup" -> made.powerup(); "horn .75" -> made.horn(.75); "horn .1" -> made.horn(.1)
                    else -> { val send = DoubleArray(made.samples(1.615)); made.horn(.615, send); made.room(send) }
                }
                // each asks the source for as much as the ones before it took, so the runner makes them all
                if (i % 3 == seed % 3 || seed == 7) add(case("${name.replace(" ", ", ")}, ${i + 1} from $seed", "synth", "seed" to JsonPrimitive("$seed"), "rate" to JsonPrimitive("$rate"), "names" to words(names.take(i + 1)), expect = heard(x)))
            }
        }
        for (sound in PetSound.entries) for (take in if (sound in setOf(PetSound.NYA, PetSound.CHIME, PetSound.THUD)) 0..2 else 1..1) {
            add(case("${sound.name.lowercase()}, take ${take + 1}", "pet", "sound" to JsonPrimitive(sound.name), "take" to JsonPrimitive("$take"), "seed" to JsonPrimitive("${21 + take}"), expect = heard(PetSounds(seed = 21 + take).make(sound, take))))
        }
        for (take in listOf(4, 9, -3)) add(case("chime, take $take", "pet", "sound" to JsonPrimitive("CHIME"), "take" to JsonPrimitive("$take"), "seed" to JsonPrimitive("21"), expect = heard(PetSounds(seed = 21).make(PetSound.CHIME, take))))
        val levels = listOf("", "0.5", "-0.25", "0.5 -0.25 1.0", "0.0 0.0")
        add(case("how loud a run is", "level", "asked" to words(levels), expect = JsonArray(levels.map { w -> w.split(" ").filter { it.isNotEmpty() }.map { it.toDouble() }.toDoubleArray().let { JsonArray(listOf(near(Synth.rms(it)), near(Synth.peak(it)))) } })))
        // its last overtone goes past what the rate holds as her voice wavers
        add(case("nyaa, take 3", "pet", "sound" to JsonPrimitive("NYAA"), "take" to JsonPrimitive("2"), "seed" to JsonPrimitive("23"), expect = heard(PetSounds(seed = 23).make(PetSound.NYAA, 2))))
        add(case("a sound at its ceiling", "loud", "asked" to steps(listOf(listOf("NYA", "0"), listOf("LAND", "2"), listOf("SCURRY", "1"), listOf("GIGGLE", "9"))), expect = JsonArray(listOf(PetSound.NYA to 0, PetSound.LAND to 2, PetSound.SCURRY to 1, PetSound.GIGGLE to 9).map { (p, k) -> heard(PetSounds(seed = 5).loud(p, k)) })))
        val all = PetSounds(rate = 8_000).render()
        add(case("every take of every sound", "render", "rate" to JsonPrimitive("8000"), "seed" to JsonPrimitive("21"), expect = JsonArray(all.map { (p, takes) -> JsonArray(listOf(JsonPrimitive(p.name)) + takes.map { x -> JsonArray(listOf(JsonPrimitive("${x.size}"), near(x[x.size / 3].toDouble()), near(x.fold(0.0) { a, y -> a + y.toDouble() * y })))}) })))
        for (run in 1..8) {
            val q = SplitMix(79_950L + run)
            val todo = List(70) {
                when (q.below(if (run == 8) 3 else 7)) {
                    0, 1, 2 -> listOf("play", "${1 + q.below(90)}", "${q.below(2_000) - 1_000}", listOf("1.0", "0.4", "0.0", "-1.0", "2.5")[q.below(if (run == 8) 2 else 5)])
                    3 -> listOf("stop", "${q.below(30)}")
                    4 -> if (q.below(6) == 0) listOf("stopAll") else listOf("fill", "7")
                    else -> listOf("fill", "${q.below(40)}")
                }
            }
            val m = if (run % 2 == 0) PetMix(1.7f) else PetMix()
            // a sound of whole thousandths, so what is mixed is a float's own arithmetic up to the last tanh
            add(case("mixed, run $run", "mix", "master" to JsonPrimitive(if (run % 2 == 0) "1.7" else "-"), "steps" to steps(todo), expect = words(todo.map { w ->
                when (w[0]) {
                    "play" -> "${m.play(FloatArray(w[1].toInt()) { i -> (w[2].toInt() + i * 13) % 1_000 / 1_000f }, w[3].toFloat())} ${m.playing}"
                    "stop" -> { m.stop(w[1].toInt()); "${m.playing}" }
                    "stopAll" -> { m.stopAll(); "${m.playing}" }
                    else -> { val out = ShortArray(w[1].toInt()) { 99 }; m.fill(out); "${out.toList()} ${m.playing}" }
                }
            })))
        }
    }

    // ---- soundtrack ---------------------------------------------------------------------------------------------------

    private fun soundtrack(): List<ParityCase> = buildList {
        val times = listOf(-1f, 0f, .00001f, .000016f, 2f, 9.7f, 36.1f, 43.8f)
        add(case("its numbers", "constants", "at" to words(times), expect = TakeoverSound.run { said("numbers" to many(MASTER, RATE, VOICE), "at" to words(times.flatMap { t -> listOf(sampleAt(t), sampleAt(t, 8_000)) })) }))
        fun track(name: String, rate: Int, seed: Int, mute: Set<Takeover.Sound>) = TakeoverSound.render(rate, seed, mute).let { x ->
            val at = List(120) { (it + 1L) * x.size / 121 }.map { it.toInt() }
            case(name, "track", "rate" to JsonPrimitive("$rate"), "seed" to JsonPrimitive("$seed"), "mute" to words(mute), expect = said("length" to x.size, "peak" to x.maxOf { kotlin.math.abs(it.toInt()) }, "squares" to near(x.fold(0.0) { s, y -> s + y.toDouble() * y }), "at" to JsonPrimitive(at.joinToString(" ")), "samples" to JsonPrimitive(at.joinToString(" ") { "${x[it]}" })))
        }
        add(track("all of it, at a quarter of the rate", 8_000, 7, emptySet()))
        add(track("with no horn and no chirp", 8_000, 7, setOf(Takeover.Sound.HORN, Takeover.Sound.CHIRP)))
        add(track("her voice and the horn alone", 8_000, 31, Takeover.Sound.entries.toSet() - setOf(Takeover.Sound.VOICE, Takeover.Sound.HORN)))
    }
}
