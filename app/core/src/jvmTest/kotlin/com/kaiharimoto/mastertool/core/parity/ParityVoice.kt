package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.voice.CommandClip
import com.kaiharimoto.mastertool.core.ai.voice.CommandTuning
import com.kaiharimoto.mastertool.core.ai.voice.Hints
import com.kaiharimoto.mastertool.core.ai.voice.Pcm
import com.kaiharimoto.mastertool.core.ai.voice.SpeechGate
import com.kaiharimoto.mastertool.core.ai.voice.Spoken
import com.kaiharimoto.mastertool.core.ai.voice.VoiceModel

/*
 * R7.12, `voice`: sound as numbers, when someone has stopped speaking, a command's clip made fit to write out, what of a
 * reply is said aloud, and the speech models. Every sound is made here of runs of one loudness, every word is made up, and a
 * model's address is held by its digest.
 */
internal object ParityVoice {
    fun lanes(): List<ParityLane> = listOf(voice())

    private fun voice(): ParityLane {
        val a = Asking()
        sound(a)
        gate(a)
        clip(a)
        heard(a)
        aloud(a)
        models(a)
        return ParityLane("voice", "com.kaiharimoto.mastertool.core.ai.voice: Pcm, SpeechGate, CommandClip, CommandTuning, Spoken, VoiceModel", a.cases)
    }

    // ---- sound as numbers -----------------------------------------------------------------------------------------

    private fun sound(a: Asking) {
        a.ask("the constants", "constants") {
            mapOf(
                "rate" to Pcm.RATE, "gate" to listOf(SpeechGate.TAIL, SpeechGate.NOTHING, SpeechGate.MOST, SpeechGate.RATIO.toDouble(), SpeechGate.FLOOR.toDouble(), SpeechGate.COMMAND_MOST),
                "clip" to listOf((CommandClip.HEAD * Pcm.RATE).toInt(), (CommandClip.TAIL * Pcm.RATE).toInt(), CommandClip.VOICED_LEAST, CommandClip.ECHO_UNDER),
                "tuning" to listOf(CommandTuning.FULL, CommandTuning.MARGIN, CommandTuning.FLOOR),
            )
        }
        val r = SplitMix(712)
        val bytes = listOf(emptyList(), listOf(7), listOf(0, 64, 0, 192), listOf(255, 127, 0, 128, 255, 255, 1, 0), listOf(255, 0, 0, 255, 9), List(41) { r.below(256) })
        for (b in bytes) for (n in listOf(b.size, b.size - 1, b.size / 2, 0).filter { it >= 0 }.distinct()) {
            a.ask("samples", "samples", "bytes" to b, "count" to n) { Pcm.samples(ByteArray(b.size) { b[it].toByte() }, n).map { it.toDouble() } }
        }
        // The last few tell a square taken as a float from one taken as a double.
        val sounds = listOf(emptyList(), listOf(0), listOf(16384, -16384), listOf(32767, -32768, 1), List(320) { r.between(-32768, 32767) }, List(77) { r.between(-600, 600) }, listOf(15963, 28713), listOf(-88, -31050, -4361, 20729), listOf(-20700, 8185, 8755, 7362), listOf(14867, 4043, 30891))
        for (s in sounds) a.ask("loudness", "rms", "sound" to s) { Pcm.rms(FloatArray(s.size) { s[it] / 32768f }).toDouble() }
    }

    // ---- when someone has finished speaking -----------------------------------------------------------------------

    /** [runs] of slices a tenth of a second long, each its loudness in ten-thousandths and how many: the state after each. */
    private fun fed(gate: SpeechGate, runs: List<Pair<Int, Int>>, step: Double): List<Any> {
        var n = 0
        val states = runs.flatMap { (level, slices) -> List(slices) { n++; gate.feed(level / 10_000f, n * step) } }
        // The states as runs too: a gate rests in one for long.
        val out = ArrayList<Pair<SpeechGate.State, Int>>()
        states.forEach { s -> if (out.lastOrNull()?.first == s) out[out.size - 1] = s to out.last().second + 1 else out += s to 1 }
        return listOf(out, gate.state, gate.done)
    }

    private fun gate(a: Asking) {
        val written = listOf(
            emptyList(), listOf(50 to 5, 1200 to 20, 60 to 15), listOf(50 to 5, 1200 to 10, 60 to 6, 1000 to 3), listOf(40 to 90), listOf(50 to 3, 2000 to 620), listOf(300 to 90), listOf(1200 to 85),
            listOf(50 to 5, 1200 to 10, 60 to 40, 1000 to 3), listOf(50 to 3, 2000 to 250),
            // At the floor and either side of it, and at the room's own ratio.
            listOf(150 to 30), listOf(151 to 30), listOf(149 to 81), listOf(100 to 5, 250 to 5, 251 to 3, 40 to 20), listOf(100 to 4, 600 to 1, 500 to 5, 501 to 2, 0 to 13), listOf(100 to 5, 200 to 10, 251 to 1, 0 to 13),
            // The room is learnt of five slices and no more, and of none once speech was heard.
            listOf(60 to 5, 140 to 40, 149 to 5, 152 to 1, 0 to 12), listOf(60 to 1, 800 to 1, 60 to 2, 155 to 9, 0 to 12), listOf(10 to 2, 400 to 3, 0 to 2, 380 to 2, 0 to 12),
            // A quiet a slice short of the tail, and as long as it; a last word as the time runs out; what is said once it is done.
            listOf(0 to 2, 900 to 1, 0 to 11, 900 to 1, 0 to 12, 900 to 4), listOf(0 to 79, 900 to 1, 0 to 12), listOf(0 to 80, 900 to 5), listOf(0 to 81), listOf(900 to 599, 0 to 1, 900 to 3),
            listOf(0 to 5, 900 to 590, 0 to 20),
        )
        val r = SplitMix(1_057)
        val drawn = List(40) { List(1 + r.below(7)) { listOf(0, 40, 90, 149, 151, 240, 375, 400, 900, 2500)[r.below(10)] to 1 + r.below(if (r.below(4) == 0) 120 else 14) } }
        for (runs in written + drawn) {
            a.ask("a turn", "gate", "runs" to runs) { fed(SpeechGate(), runs, 0.1) }
            a.ask("a key held", "held", "runs" to runs) { fed(SpeechGate.pushToTalk(), runs, 0.1) }
        }
        for ((i, k) in listOf(listOf(500, 2000, 5000), listOf(0, 300, 400), listOf(1200, 100, 60000), listOf(250, 8000, 1000)).withIndex()) for (learns in listOf(true, false)) {
            val runs = listOf(50 to 3, 2000 to 6, 120 to 9, 400 to 8, 0 to 40)
            a.ask("a gate of its own ${i + 1}", "own", "tail" to k[0], "nothing" to k[1], "most" to k[2], "learns" to learns, "runs" to runs) { fed(SpeechGate(k[0] / 1000.0, k[1] / 1000.0, k[2] / 1000.0, learns), runs, 0.25) }
        }
    }

    // ---- a command's clip -----------------------------------------------------------------------------------------

    /** Runs of a loudness in ten-thousandths, as a sound that goes from one side to the other. */
    private fun tone(runs: List<Pair<Int, Int>>): FloatArray = runs.flatMap { (level, n) -> List(n) { if (it % 2 == 0) level / 10_000f else -level / 10_000f } }.toFloatArray()

    private fun clip(a: Asking) {
        val click = listOf(5000 to 800, 0 to 6400, 5000 to 800)
        val r = SplitMix(87)
        val clips = listOf(
            emptyList(), listOf(900 to 100), listOf(900 to 319), listOf(900 to 320), listOf(900 to 4320), listOf(900 to 4321), listOf(900 to 4639), listOf(900 to 4640), listOf(900 to 4960), click,
            listOf(0 to 3200, 2000 to 4800, 0 to 3200), listOf(150 to 6400), listOf(151 to 6400), listOf(0 to 2400, 900 to 320, 0 to 320, 900 to 330, 0 to 1600), listOf(0 to 2400, 900 to 160, 0 to 3000),
        ) + List(12) { List(1 + r.below(6)) { listOf(0, 100, 149, 153, 220, 900)[r.below(6)] to 1 + r.below(3000) } }
        for (c in clips) a.ask("a clip", "clip", "runs" to c) {
            val whole = tone(c)
            val cut = CommandClip.trim(whole)
            listOf(cut.size, cut.take(2).map { it.toDouble() }, cut.takeLast(2).map { it.toDouble() }, CommandClip.voiced(whole), CommandClip.voiced(cut))
        }
        val lengths = listOf(-1L, 0, 1, 20, 1000, 2000, 14_079, 14_080, 14_081, 14_100, 18_000, 18_010, 18_020, 18_021, 28_700, 28_720, 28_721, 29_000, 30_000, 120_000, 42_949_671_000, 42_949_672_000, 42_949_673_000, 99_999_999_999)
        a.ask("how much of the window is read", "tuned", "lengths" to lengths) { lengths.map { CommandTuning.audioCtx(it / 1000.0) } }
        a.ask("of no length, or no end", "endless") { listOf(CommandTuning.audioCtx(Double.NaN), CommandTuning.audioCtx(Double.POSITIVE_INFINITY), CommandTuning.audioCtx(Double.NEGATIVE_INFINITY)) }
    }

    // ---- what was written out -------------------------------------------------------------------------------------

    private val written = listOf(
        "", " ", ".", "...", "Thanks for watching!", " Thank you for watching. ", "Thank you so much for watching", "Thanks for watching, bye!", "Bye.", "bye-bye", "Goodbye", "Subtitles by the Lantern community", "subtitlesby", "Transcribed by nobody",
        "Transcript by nobody", "Captions by nobody", "Translated by nobody", "The captions by nobody", "[BLANK_AUDIO]", "(wind)", "[a] b", "Um.", "uh", "Hmm...", "oh", "So,", "so what", "you", "You there", "Thanks", "thanks a lot", "like and subscribe", "Subscribe!", "please   subscribe",
        "yes", "No response.", "end turn", "The end.", "summon Paper Lantern to monster zone 3", "\u00e9", "\u00e9t\u00e9", "\u212a", "b\u212aye", "so\u00a0", "\u3000um\u3000",
        "no response, no response, no response, no response, no", "and turn, and turn,", "summon, Paper Lantern to zone 3, summon, Paper Lantern to zone 3, sum", " attack their monster 1 with my monster 3 ", "set h4 to spell 2",
        "yes yes", "yes, yes.", "yes yes no", "yes yes ye", "yes yes y s", "a b a b a", "a b a b c", "a b a b b", "a a b a a b", "... ... ...", "... a ... a", "... a ...", "a ... a ...", "a ... a \u2026", "draw; draw; draw", "Draw. draw! DRAW?", "draw\ndraw\tdraw", "draw\u00a0draw draw\u00a0draw",
        "draw \u2026 draw \u2026", "one, two;. one, two;.", "ten ten te", "te ten te", "ten te ten", "x", "x x", "7 7 7", "m1 m1", "m1 m2", "\u00e9 \u00e9", "\u00e9 a \u00e9 a", "end  turn   end turn", "draw draw \u2026", "yes yes -", "no\u3000no \u2026", "\"end\" \"end\"",
    )

    private val pieces = listOf(" ", ", ", "... ", "draw", "draw draw", "no response, ", "end turn", "bye", "[", "]", "um", "Paper Lantern", "\u2026", "\u00a0")

    private val primed = Hints.prompt(listOf("Paper Lantern & Moth", "Heron, the First Bird", "yes", "Tide  Herald", " Owl"), 120).split(", hand trap").first()

    private fun heard(a: Asking) {
        val texts = (written + ParityStir.texts("voice written", written, pieces)).distinct()
        for (some in texts.chunked(40)) a.ask("what was written", "written", "texts" to some) { some.map { listOf(CommandClip.isNothing(it), CommandClip.unrepeat(it)) } }
        val words = listOf("end turn", "No response!", "heron")
        val echoed = (listOf("Paper Lantern & Moth.", "paper lantern moth", "Paper Lantern", "Heron", "the first bird", "The First Bird!", "yes", "tide herald", "Owl", "owl.", "", "...", "end turn", "End  Turn.", "no response", "summon Paper Lantern & Moth") + ParityStir.texts("voice echoed", listOf(primed, "Paper Lantern & Moth", "end turn"), pieces)).distinct()
        val primings = listOf(primed, primed + ", end turn, no response, battle phase", "", "end turn", "Paper Lantern & Moth,the first bird", "... ..., a b")
        for (p in primings) for (some in echoed.chunked(40)) a.ask("the priming echoed", "echoes", "hints" to p, "words" to words, "texts" to some) {
            some.map { t -> listOf(0, 200, 499, 500, 501, 1100).map { ms -> CommandClip.echoes(t, p, ms / 1000.0, words) } + CommandClip.echoes(t, p, 0.1) }
        }
    }

    // ---- what is said aloud ---------------------------------------------------------------------------------------

    private val replies = listOf(
        "", " \n ", "> \u00a0", "- \u00a0", "- \u3000x\u3000\n- y\u00a0", "> \u00a0quoted\u00a0", "` `", "**\u00a0**", "1. \u2003\n\nThen.", "\u3000one\u3000", "Hello", "Hello.", "Really?", "Go!", "So:", "One\ntwo", "# A heading", "# A heading\n\nWords", "---", "> quoted *softly*", "\u00a0", "Say \u201cyes\u201d", "ends\u3002",
        "**Side in** [[Paper Lantern]] going second.\n\n```compare\nOut:\n1 Moth & Owl\nIn:\n1 Paper Lantern\n```",
        "- first\n- second\n\n| a | b |\n| --- | --- |\n| 1 | 2 |\n\n```chart\n{}\n```", "1. one.\n2. two\n3. **three**", "- a\n- \n- c", "`code`  said\t twice", "```\nlet x = 1\n```", "```cards\n3 Paper Lantern\n```\n\nThose.",
        "```deck\nMain:\n3 Paper Lantern\n```\n\n```line\n1. [[Paper Lantern]] draws\n```\n\n```board\nMonsters: Paper Lantern\n```", "First words. Second words. Third words\n\nA new line. And another", "\ud83c\udccf cards \ud83c\udccf\ud83c\udccf and more", "a [[Paper Lantern|the lamp]] b",
        "One. Two. Three. Four. Five. Six.\n\n| a |\n| --- |\n| 1 |", "nostops " + "word ".repeat(300), "Many words. ".repeat(100), "- " + "item ".repeat(100) + "\n- two",
    )

    private fun aloud(a: Asking) {
        val texts = (replies + ParityStir.texts("voice spoken", replies, listOf("\n\n", "\n- ", "**", "```", "```chart\n{}\n```", "| a |\n| --- |\n", ". ", "?", "[[", "]]", "\u00a0"))).distinct()
        for (t in texts) a.ask("said aloud", "spoken", "reply" to t) { listOf(whole(Spoken.of(t))) + SIZES.map { n -> whole(Spoken.of(t, n)) } }
    }

    private val SIZES = listOf(0, 1, 5, 12, 13, 28, 60)

    /** Kotlin cuts a character of two units in half; no voice says a half, and the port leaves it out. */
    private fun whole(t: String): String = buildString { t.forEachIndexed { i, c -> if (!c.isSurrogate() || (c.isHighSurrogate() && t.getOrNull(i + 1)?.isLowSurrogate() == true) || (c.isLowSurrogate() && t.getOrNull(i - 1)?.isHighSurrogate() == true)) append(c) } }

    // ---- the speech models ----------------------------------------------------------------------------------------

    private fun models(a: Asking) {
        a.ask("the models", "models") { VoiceModel.entries.map { m -> listOf(m.id, m.label, m.bytes, m.sha256, m.about, m.file, digested(m.url), m.megabytes) } }
        val ids = listOf(null, "", "base", "base.en", "tiny.en", "small.en", "BASE", " base", "BASE_EN", "tiny", "a model of another day")
        a.ask("the model a setting names", "model", "ids" to ids) { ids.map { VoiceModel.of(it).id } }
    }
}
