package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.avatar.Expression
import com.kaiharimoto.mastertool.core.ai.chessy.CHESSY_NAME
import com.kaiharimoto.mastertool.core.ai.chessy.Box
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyCrewPlan
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyEye
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyFaces
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyFrame
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyLids
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyLine
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyLips
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyMarks
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyMood
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyMoodBlend
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyMoods
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyPack
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyParts
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyPlace
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyPoint
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyRig
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyType
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyVoice
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyWarp
import com.kaiharimoto.mastertool.core.ai.chessy.LayerPose
import com.kaiharimoto.mastertool.core.ai.chessy.SlashCommand
import com.kaiharimoto.mastertool.core.ai.chessy.Speech
import com.kaiharimoto.mastertool.core.ai.chessy.SpeechText
import com.kaiharimoto.mastertool.core.ai.chessy.SwingGroup
import com.kaiharimoto.mastertool.core.ai.chessy.TakeoverGate
import com.kaiharimoto.mastertool.core.parity.ParityFace.many
import com.kaiharimoto.mastertool.core.parity.ParityFace.marks
import com.kaiharimoto.mastertool.core.parity.ParityFace.byTens
import com.kaiharimoto.mastertool.core.parity.ParityFace.said
import com.kaiharimoto.mastertool.core.parity.ParityFace.script
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.case
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.sha
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.steps
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.words
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import kotlinx.serialization.KSerializer
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlin.math.nextDown
import kotlin.math.nextUp

/*
 * R7.8a, Chessy: how her pictures move, her moods, her mouth, her words and her copies. Her pack here is a made-up one.
 * What a float and a digest stand for is `ParityFace`'s. Her longer words are held by their SHA-256 and length.
 */
internal object ParityChessy {
    /** The lanes with a random group, for `ParityStir`. */
    fun stirred(): List<ParityLane> = listOf(
        ParityLane("chessy-speech", "com.kaiharimoto.mastertool.core.ai.chessy.SpeechText", speech()),
        ParityLane("chessy-pack", "com.kaiharimoto.mastertool.core.ai.chessy: ChessyPack, ChessyParts, ChessyLids", packs()),
        ParityLane("chessy-words", "com.kaiharimoto.mastertool.core.ai.chessy: SlashCommand, TakeoverGate, ChessyFaces, ChessyType, ChessyLine, ChessyVoice", worded()),
    )

    fun lanes(): List<ParityLane> = listOf(
        ParityLane("chessy-rig", "com.kaiharimoto.mastertool.core.ai.chessy: ChessyRig, SwingGroup, Speech", rigs()),
        ParityLane("chessy-warp", "com.kaiharimoto.mastertool.core.ai.chessy.ChessyWarp", warps()),
        ParityLane("chessy-moods", "com.kaiharimoto.mastertool.core.ai.chessy: ChessyMoods, ChessyMarks, ChessyMoodBlend", moods()),
        ParityLane("chessy-crew", "com.kaiharimoto.mastertool.core.ai.chessy: ChessyPoint, ChessyPlace, ChessyCrewPlan", crew()),
    ) + stirred()

    internal fun number(r: SplitMix, from: Float, to: Float): Float = from + (to - from) * r.below(10_001) / 10_000f
    internal fun held(t: String) = "${ParityJson.sha256(t.encodeToByteArray())} ${t.length}"
    internal fun around(vararg at: Float): List<Float> = at.flatMap { listOf(it.nextDown(), it, it.nextUp()) }

    // ---- chessy-rig ---------------------------------------------------------------------------------------------------

    private fun at(s: Speech.At) = s.run { many(open, stress, u) }
    private fun framed(f: ChessyFrame) = f.run { many(yaw, pitch, cosYaw, sinYaw, cosPitch, sinPitch, roll, bob, many(swingX), many(swingY), earL, earR, blink, blinkOpen, mouth, rimMix, lively) }

    private fun rigs(): List<ParityCase> = buildList {
        add(case("its numbers", "constants", expect = ChessyRig.run {
            said(
                "LIVELY_TURN" to LIVELY_TURN, "MAX_STEP" to MAX_STEP, "PIECE" to PIECE, "LIVELY_SWAY" to LIVELY_SWAY, "YAW" to YAW, "PITCH" to PITCH, "ROLL" to ROLL, "HEAD_W" to HEAD_W, "HEAD_Z" to HEAD_Z, "ROLL_DRIFT" to ROLL_DRIFT, "ROLL_NOD" to ROLL_NOD,
                "GLANCE_X" to GLANCE_X, "GLANCE_Y" to GLANCE_Y, "GLANCE_MIN" to GLANCE_MIN, "GLANCE_SPAN" to GLANCE_SPAN, "GLANCE_GLIDE" to GLANCE_GLIDE, "BREATH" to BREATH, "BLINK_CLOSE" to BLINK_CLOSE, "BLINK_HOLD_MIN" to BLINK_HOLD_MIN,
                "BLINK_HOLD_MAX" to BLINK_HOLD_MAX, "BLINK_OPEN" to BLINK_OPEN, "BLINK_MEDIAN" to BLINK_MEDIAN, "BLINK_SPREAD" to BLINK_SPREAD, "GAP_MIN" to GAP_MIN, "GAP_MAX" to GAP_MAX, "TALK_BLINKS" to TALK_BLINKS, "GLANCE_BLINK" to GLANCE_BLINK,
                "P_GLANCE_BLINK" to P_GLANCE_BLINK, "BLINK_REST" to BLINK_REST, "DOUBLE" to DOUBLE, "DOUBLE_MIN" to DOUBLE_MIN, "DOUBLE_SPAN" to DOUBLE_SPAN, "EAR_FLICK" to EAR_FLICK, "EAR_LAG" to EAR_LAG, "EAR_HOP" to EAR_HOP, "BODY_LAG" to BODY_LAG,
                "BODY_ANGLE" to BODY_ANGLE, "CARRY_SHARE" to CARRY_SHARE, "BOW_THROW" to BOW_THROW,
                "swings" to words(SwingGroup.entries.map { it.run { "$name $ordinal ${many(k, c, g, maxX, maxY, angle)}" } }), "speech" to Speech.length,
            )
        }))
        val blinks = (listOf(-1f, 0f, 10f, 300f) + around(45f, 85f, 100f, 125f, 185f, 225f)).flatMap { b -> listOf(185f, 200.5f, 225f).map { listOf(b, it) } }
        val breaths = (0..40).map { it / 40f } + around(.4f) + listOf(1f.nextDown())
        val spoken = (0..700).map { it * 37.7f - 400f } + around(Speech.length) + listOf(1e6f, 12_000f)
        add(case("its curves", "curves", "blink" to steps(blinks), "breath" to words(breaths), "speech" to words(spoken), expect = said(
            "blink" to words(blinks.map { (b, l) -> ChessyRig.blinkCurve(b, l) }), "breath" to words(breaths.map { ChessyRig.breathCurve(it) }), "speech" to words(spoken.map { at(Speech.at(it)) }),
        )))
        for (run in 1..36) add(rigRun(run))
        fun steps(n: Int, x: String, y: String, lively: Boolean = true, body: String = "0.0") = List(n) { listOf("step", "16.0", x, y, "false", "true", "1.0", "0.0", "0.0", "4.0", "1.0", body, "0.0", "$lively") }
        // a look held still for long, a small step of it across, then up, and a blink with nothing else going on
        add(rigRun("a look moved a little", 77, false, 1f, false, steps(700, "0.0", "0.0") + steps(90, "0.07", "0.0") + steps(90, "0.07", "0.07") + steps(200, "0.07", "0.07") + steps(90, "0.07", "0.018") + steps(200, "0.07", "0.07", false)))
        // her body's place not known for a while, and a twitch of neither side
        add(rigRun("her body lost and found", 78, false, 1f, false, steps(20, "-", "-") + steps(10, "-", "-", body = "12.0") + steps(5, "-", "-", body = "NaN") + steps(20, "-", "-", body = "3.0") + listOf(listOf("twitch", "0")) + steps(20, "-", "-")))
    }

    private fun rigRun(run: Int): ParityCase {
        val r = SplitMix(78_500L + run)
        val still = run % 9 == 0
        val depth = if (run % 4 == 0) .6f else 1f
        // A calm loop's long steps, a brisk one's short ones, and both.
        val calm = run % 3 == 0
        val wordy = run % 4 == 1
        var aim = listOf("-", "-")
        var talking = false
        var blinks = true
        var mood = listOf("1.0", "0.0", "0.0", "4.0", "1.0")
        var body = listOf("0.0", "0.0")
        var lively = run % 2 == 0
        val todo = buildList {
            repeat(if (calm) 420 else 380) {
                when (r.below(26)) {
                    0, 1 -> aim = listOf("${number(r, -1.4f, 1.4f)}", "${number(r, -1.4f, 1.4f)}")
                    2 -> aim = listOf("-", "-")
                    3 -> talking = !talking
                    4 -> blinks = r.below(4) > 0
                    5 -> mood = listOf("${number(r, 0f, 3f)}", "${number(r, -.3f, .3f)}", "${number(r, -.3f, .3f)}", listOf("4.0", "1.0", "6.2", "14.0", "2.8")[r.below(5)], "${number(r, .5f, 1.5f)}")
                    6 -> add(listOf("twitch", "${r.below(2) * 2 - 1}"))
                    7 -> add(listOf("blink"))
                    8 -> add(listOf("ring", "${number(r, .2f, 6f)}"))
                    9 -> add(listOf("carry", "${number(r, -300f, 300f)}", "${number(r, -300f, 300f)}"))
                    10 -> add(listOf("carry", "0.0", "0.0"))
                    11 -> lively = !lively
                    12 -> if (wordy) add(listOf("feed", "${1 + r.below(9)}"))
                }
                if (r.below(3) == 0) body = listOf("${number(r, -40f, 40f)}", "${number(r, -60f, 20f)}")
                val dt = if (calm) listOf(65.5f, 65f, 115f, 160f, 400f)[r.below(5)] else listOf(16.6667f, 16.6667f, 16.6667f, 8f, 20f, 20.5f, 40f, if (r.below(3) == 0) 0f else 33f)[r.below(8)]
                add(listOf("step", "$dt") + aim + listOf("$talking", "$blinks") + mood + body + listOf("$lively"))
            }
        }
        return rigRun("run $run", if (run == 1) 1 else run * 104_729 - 1_500_000, still, depth, wordy, todo)
    }

    private fun rigRun(name: String, seed: Int, still: Boolean, depth: Float, wordy: Boolean, todo: List<List<String>>): ParityCase {
        val whole = ArrayList<String>()
        val rig = ChessyRig(seed, still, depth)
        val said = if (wordy) SpeechText() else null
        var fed = ""
        val seen = todo.mapIndexed { i, w ->
            when (w[0]) {
                "twitch" -> { rig.twitch(w[1].toInt()); "" }
                "blink" -> { rig.blinkNow(); "" }
                "ring" -> { rig.ring(w[1].toFloat()); "" }
                "carry" -> { rig.carry(w[1].toFloat(), w[2].toFloat()); "" }
                "feed" -> { fed += "Seven cards, and then another. ".repeat(w[1].toInt()); said!!.feed(fed); "" }
                else -> {
                    fun f(k: Int) = w[k].toFloat()
                    val f = rig.step(f(1), w[2].toFloatOrNull(), w[3].toFloatOrNull(), w[4] == "true", w[5] == "true", f(6), f(7), f(8), f(9), f(10), f(11), f(12), said, w[13] == "true")
                    if (i % 60 == 30) whole += framed(f)
                    "${f.lively} ${f.blink} ${f.mouth} ${framed(f)}"
                }
            }
        }
        return case(name, "run", "rig" to words(listOf(seed, still, depth, wordy)), "steps" to script(told(todo)), expect = said("seen" to byTens(seen), "whole" to words(whole), "end" to framed(rig.frame)))
    }

    /** A step of time with what is asked of her said once, as `now` and each part that changed by its place. */
    private fun told(todo: List<List<String>>): List<List<String>> = buildList {
        var now = emptyList<String>()
        for (w in todo) {
            if (w[0] != "step") { add(w); continue }
            val asked = w.drop(2)
            val changed = asked.indices.filter { asked[it] != now.getOrNull(it) }
            if (changed.isNotEmpty()) add(listOf("now") + changed.map { "$it=${asked[it]}" })
            now = asked
            add(w.take(2))
        }
    }

    // ---- chessy-speech ------------------------------------------------------------------------------------------------

    private val syllabic = listOf(
        "", "a", "strength", "table", "tee", "make", "made", "agree", "banana", "encyclopaedia", "uninterruptedly", "e", "the", "ale", "apple", "queue", "MAKE", "0", "12", "123", "123456789", "1234567890123", "12a", "\u0663\u0664\u0665", "\uff11\uff12",
        "\u306b\u3083\u30fc", "\u306b\u3083", "\u3063\u3068", "\u5c71\u7530\u592a\u90ce\u4e09\u56db\u4e94", "\u30ad\u30e3\u30c3\u30c8", "\u3083", "\u3040", "\u30ff", "\u3100", "\u4e00", "\u9fff", "\ua000", "\u3083a", "\u00e9t\u00e9", "\u00c5ngstr\u00f6m", "na\u00efve", "\u0153uf",
        "don't", "l\u2019\u00e9t\u00e9", "\ud83c\udccf", "xyz", "'", "rhythm", "aeiou", "aXeXiXoXuXyXaX", "\u0130stanbul", "e\u0301",
    )
    private val replies = listOf(
        "Hello there. I found three cards, and one of them is good!\nShall we look?\n",
        "Here is the list:\n\n| Card | Copies |\n| --- | --- |\n| A | 3 |\n\nThat is all of it.\n```kotlin\nval x = 1\n```\nAnd then we go on \u2014 slowly \u2013 to the end\u2026 \n",
        "See https://a.example/page and www.b.example now; or `this code` and `more of it here` done.\n",
        "\u306b\u3083\u3042\u3001\u3053\u3093\u306b\u3061\u306f\u3002 Nya! It's a cat\u2019s 12 lives: 1, 2, 345.\n",
        "Use `this` once, then speak on. And ``that`` too, and speak on again.\n", "``` a ` b\nmore ` of it ` | here\n```\nand now spoken again.\nmid ``` line | bars and more\n| ` a row\nthen words\n", "x ``` y ``` z\n```\nin | it\n```\nout of it ", "``two`` ticks begin this\nand it goes on\n", "a:/b wwwide www b:c\uff01 so\uff1f then ", "word", " ", "", "a b c d e f g h i j k l m n o p q r s t u v w x y z ", "\u00a0odd\u2003spaces\u001f here\u0085there \r\nnext ",
    )
    private val speechWords = listOf("```", "`", "\n", "|", " ", ". ", "\u3002", "\u306b\u3083", "://", "www.", "12", "uninterrupted", "'", "\u2014", "\n\n")

    private fun spoken(name: String, parts: List<List<String>>): ParityCase {
        val s = SpeechText()
        return case(name, "speech", "steps" to steps(parts), expect = words(parts.map { w ->
            when (w[0]) {
                "feed" -> { s.feed(w[1]); "${s.behind}" }
                else -> { repeat(w[2].toInt()) { s.advance(w[1].toFloat()) }; "${at(s.now)} ${s.behind}" }
            }
        }))
    }

    /** A text fed as it streams, a few characters at a time, and spoken meanwhile. */
    private fun streamed(r: SplitMix, text: String): List<List<String>> = buildList {
        var at = 0
        while (at < text.length) {
            at = minOf(text.length, at + 1 + r.below(24))
            if (at < text.length && text[at].isLowSurrogate()) at++
            add(listOf("feed", text.substring(0, at)))
            repeat(r.below(3)) { add(listOf("advance", listOf("16.7", "20.0", "65.0", "400.0")[r.below(4)], "${1 + r.below(4)}")) }
        }
        repeat(14) { add(listOf("advance", "${listOf(20f, 61.3f, 150f)[r.below(3)]}", "${1 + r.below(3)}")) }
    }

    private fun speech(): List<ParityCase> = buildList {
        add(case("its numbers", "constants", expect = SpeechText.run {
            said("SYLLABLE" to SYLLABLE, "WORD_GAP" to WORD_GAP, "PAUSE_COMMA" to PAUSE_COMMA, "PAUSE_STOP" to PAUSE_STOP, "PAUSE_LINE" to PAUSE_LINE, "LAG" to LAG, "HURRY" to HURRY, "SILENT" to at(SILENT))
        }))
        val texts = replies + ParityStir.texts("chessy-reply", replies, speechWords)
        val said = syllabic + ParityStir.texts("chessy-word", syllabic.filter { it.isNotEmpty() }, listOf("e", "le", "ee", "\u3083", "\u306b", "1", "y", "\u00e9", "'"))
        for ((i, group) in said.chunked(60).withIndex()) add(case("syllables ${i + 1}", "syllables", "said" to words(group), expect = words(group.map { SpeechText.syllablesOf(it) })))
        texts.forEachIndexed { i, t ->
            // whole, and as it streams
            add(spoken("reply ${i + 1}, whole", listOf(listOf("feed", t)) + List(26) { listOf("advance", "${30 + it * 11}.5", "${1 + it % 3}") }))
            if (i < replies.size) add(spoken("reply ${i + 1}, as it comes", streamed(SplitMix(78_600L + i), t)))
        }
        val r = SplitMix(78_650)
        add(spoken("another reply begun, and one cut short", replies.take(4).flatMap { t -> streamed(r, t).take(12) } + listOf(listOf("feed", "Hello there. I found "), listOf("feed", "Hello there. I lost it "), listOf("advance", "90.0", "4"), listOf("feed", "Hello"), listOf("advance", "90.0", "2"), listOf("feed", "Hello again now "), listOf("advance", "90.0", "5"))))
        // so long that what is spoken is let go of
        val long = "A very uninterrupted sentence about cards. ".repeat(90)
        add(spoken("a long one", (1..60).flatMap { i -> listOf(listOf("feed", long.take(i * 60) + if (long[i * 60] == ' ') " " else ""), listOf("advance", "250.0", "7")) }))
    }

    // ---- chessy-pack --------------------------------------------------------------------------------------------------

    private fun pic(r: SplitMix, file: String) = """{"x":${r.below(900)},"y":${r.below(1200)},"w":${20 + r.below(700)},"h":${20 + r.below(700)},"file":"$file"}"""

    /** A made-up pack with every layer her warp knows by name. */
    private val pack: String = SplitMix(78_700).let { r ->
        val layers = listOf(
            "back" to "field", "neck" to "field", "ear-l" to "rigid", "ear-r" to "rigid", "face" to "field", "side-l" to "field", "side-r" to "field", "bow-lo" to "field", "bow-up" to "rigid", "lock-l" to "field", "lock-r" to "field", "bell" to "rigid", "tongue" to "field", "bangs" to "other",
        ).mapIndexed { i, (id, rig) ->
            val anchor = if (rig != "field" || id == "neck") ""","anchor":[${200 + r.below(900)}.5,${300 + r.below(1200)}]""" else ""
            val rim = if (i % 3 == 0) ""","rim":${pic(r, "rim-$id.webp")}""" else ""
            """{"id":"$id","z":${r.below(200) - 60}e-2,"rig":"$rig"$anchor,"order":$i,"perface":${id == "face"}${if (id == "face") "" else ""","pic":${pic(r, "$id.webp")}"""}$rim}"""
        }
        val faces = """{"grin":{"kao":"(=)","name":"Grin","features":${pic(r, "grin.webp")},"brows":${pic(r, "grin-brows.webp")}},"tongue":{"features":${pic(r, "tongue-face.webp")},"tongue":${pic(r, "tongue.webp")},"tongue_root":[640.5,1190]},"plain":{}}"""
        val parts = """{"blink":${pic(r, "blink.webp")},"closed":${pic(r, "closed.webp")},"cline":${pic(r, "cline.webp")},"talk":[${pic(r, "talk-1.webp")},${pic(r, "talk-2.webp")}],"closedBy":{"grin":${pic(r, "closed.webp")}},"openBy":{"grin":${pic(r, "open.webp")},"tongue":${pic(r, "open-t.webp")}},"blinkBy":{"grin":${pic(r, "blink-g.webp")}}}"""
        """{"w":1320,"h":1740,"sphere":{"cx":631.5,"cy":905,"rx":470.25,"ry":560},"closed_cx":633.5,"layers":[${layers.joinToString(",")}],"faces":$faces,"parts":$parts,"later":{"a":[1]}}"""
    }

    private val half = SplitMix(78_701).let { r ->
        fun ys(n: Int, from: Int) = List(n) { "${from + r.below(60)}.${r.below(100)}" }.joinToString(",", "[", "]")
        fun lid(n: Int, pupil: String) = """{"skin":${pic(r, "skin.webp")},"lash":${pic(r, "lash.webp")},"x0":${300 + r.below(80)},"dx":${if (n == 3) 0 else 12},"top":${ys(n, 880)},"bottom":${ys(n, 1000)}$pupil}"""
        val pupil = ""","pupil":{"pic":${pic(r, "pupil.webp")},"bed":${pic(r, "bed.webp")},"cx":402.5,"top":905.5,"bottom":990.25,"floor":1030}"""
        val low = ""","pupil":{"pic":${pic(r, "pupil.webp")},"bed":${pic(r, "bed-2.webp")},"cx":402.5,"top":905.5,"bottom":990.25,"floor":980}"""
        listOf(lid(12, pupil), lid(2, low), lid(1, pupil), lid(0, pupil), lid(3, ""), lid(9, ""))
    }

    private val parts: String = SplitMix(78_702).let { r ->
        fun sides(n: String) = """{"l":${pic(r, "$n-l.webp")},"r":${pic(r, "$n-r.webp")}}"""
        """{"eyes":{"wide":${sides("wide")},"shut":${sides("shut")}},"mouths":{"fangs":${pic(r, "fangs.webp")}},"lids":{"grin":${sides("lid")}},"brows":{"grin":${sides("brow")},"fangs":${sides("wide")}},"frown":${pic(r, "frown.webp")},"halfLids":{"sly":{"l":${half[0]},"r":${half[1]}},"wide":{"l":${half[5]}}}}"""
    }

    private val every = Json { encodeDefaults = true; ignoreUnknownKeys = true }

    private fun <T> read(s: KSerializer<T>, text: String, read: (String) -> T, files: (T) -> List<String>): JsonElement = try {
        val v = read(text)
        said("written" to every.encodeToString(s, v), "sparse" to Json.encodeToString(s, v), "files" to words(files(v)))
    } catch (e: SerializationException) {
        JsonPrimitive("threw")
    } catch (e: IllegalArgumentException) {
        JsonPrimitive("threw")
    }

    private fun packs(): List<ParityCase> = buildList {
        add(case("its numbers", "constants", expect = ChessyLids.run { said("FADE_BELOW" to FADE_BELOW, "OPEN_FROM" to OPEN_FROM, "PUPIL_GAP" to PUPIL_GAP, "DIR" to ChessyPack.DIR) }))
        val bare = """{"w":1,"h":2,"sphere":{"cx":1,"cy":2,"rx":3,"ry":4},"closed_cx":5,"layers":[],"faces":{},"parts":{"blink":${pic(SplitMix(1), "a")},"closed":${pic(SplitMix(2), "a")},"cline":${pic(SplitMix(3), "b")},"talk":[],"closedBy":{},"openBy":{},"blinkBy":{}}}"""
        val docs = listOf(pack, bare, bare.dropLast(1) + ""","closedLength":0.5,"closedDy":3}""", bare.replace("\"w\":1", "\"w\":\"1\""), bare.replace("\"h\":2,", ""), bare.replace("\"faces\":{}", "\"faces\":{\"a\":{},\"a\":{\"kao\":\"k\"}}"), "", "{}", "[]", pack.replace("\"anchor\":[", "\"anchor\":[null,"))
        (docs + ParityStir.documents("chessy-pack", listOf(pack, bare))).forEachIndexed { i, t -> add(case("pack ${i + 1}", "pack", "text" to JsonPrimitive(t), expect = read(ChessyPack.serializer(), t, ChessyPack::read) { it.files })) }
        val few = """{"eyes":{},"mouths":{},"lids":{},"brows":{}}"""
        (listOf(parts, few, "{}", few.dropLast(1) + ""","halfLids":null}""", few.dropLast(1) + ""","frown":null}""") + ParityStir.documents("chessy-parts", listOf(parts, few))).forEachIndexed { i, t ->
            add(case("parts ${i + 1}", "parts", "text" to JsonPrimitive(t), expect = read(ChessyParts.serializer(), t, ChessyParts::read) { it.files }))
        }
        val p = ChessyPack.read(pack)
        val asked = listOf("back", "bell", "none", "", "face")
        val m = ChessyParts.read(parts)
        val sides = listOf("sly" to "l", "sly" to "r", "wide" to "l", "wide" to "r", "shut" to "l", "sly" to "")
        add(case("what is asked of them", "asked", "pack" to JsonPrimitive(pack), "parts" to JsonPrimitive(parts), "layers" to words(asked), "lids" to steps(sides.map { it.toList() }), expect = said(
            "layers" to words(asked.map { p.layer(it)?.z }), "lids" to words(sides.map { (k, s) -> m.halfLid(k, s)?.x0 }),
        )))
        half.forEachIndexed { i, text ->
            val h = every.decodeFromString(com.kaiharimoto.mastertool.core.ai.chessy.HalfLid.serializer(), text)
            val at = (0..24).flatMap { x -> listOf(-.5f, 0f, .07f, .15f, .4f, .979f, .98f, 1f, 1.2f).map { listOf(280f + x * 9.7f, it) } } + listOf(listOf(h.x0.toFloat(), .5f), listOf(h.x0 + 12f, .5f), listOf(1e9f, 0f))
            add(case("a lid coming down ${i + 1}", "lids", "lid" to JsonPrimitive(text), "at" to steps(at), expect = words(at.map { (x, o) -> ChessyLids.run { many(drop(h, x, o), cut(h, x, o), push(h, o), lidFade(o), drawn(o)) } })))
        }
    }

    // ---- chessy-warp --------------------------------------------------------------------------------------------------

    private fun warps(): List<ParityCase> = buildList {
        val p = ChessyPack.read(pack)
        val ids = p.layers.map { it.id } + "nothing"
        add(case("its tables", "tables", "ids" to words(ids), expect = ChessyWarp.run { said("GROW" to GROW, "tables" to words(ids.map { "${BOB[it]} ${GROUP[it]} ${CLIPPED[it]}" })) }))
        val short = pack.replace("\"rig\":\"rigid\",\"anchor\":[", "\"rig\":\"rigid\",\"anchor\":[1],\"was\":[")
        val headless = pack.replace("\"id\":\"side-l\"", "\"id\":\"side-x\"")
        val rootless = pack.replace("[640.5,1190]", "[640.5]")
        for (run in 1..14) {
            val r = SplitMix(78_800L + run)
            val text = listOf(pack, headless, short, rootless).getOrElse(run - 11) { pack }
            val own = ChessyPack.read(text)
            val f = ChessyFrame()
            val turned = List(26) {
                if (run == 2) "0.0" else "${number(r, -.4f, .4f)}"
            }.toMutableList().also { w -> if (run % 5 == 0) w[2] = "0.0"; w[3] = "${number(r, -3f, 3f)}"; for (i in 4..11) w[i] = "${number(r, -30f, 30f)}"; for (i in 12..19) w[i] = "${number(r, -20f, 20f)}" }
            fun v(i: Int) = turned[i].toFloat()
            f.yaw = v(0); f.pitch = v(1); f.roll = v(2); f.bob = v(3)
            for (g in 0 until 8) { f.swingX[g] = v(4 + g); f.swingY[g] = v(12 + g) }
            f.earL = v(20); f.earR = v(21)
            val asked = ids.flatMap { id -> listOf("grin", "tongue", "other").take(if (id == "tongue") 3 else 1).flatMap { face -> listOf(true, false).take(if (r.below(3) == 0) 2 else 1).map { own -> listOf(id, face, "$own") } } }
            val pose = LayerPose()
            val points = List(9) { listOf(number(r, -100f, 1420f), number(r, -100f, 1840f)) } + listOf(listOf(p.sphere.cx, p.sphere.cy), listOf(631f, 400f), listOf(700f, 660f))
            val neck = listOf(640f, 1500f)
            val out = FloatArray(2 * points.size + 1)
            add(case("a frame, run $run", "frame", "pack" to JsonPrimitive(text), "frame" to words(turned), "layers" to steps(asked), "points" to steps(points), "neck" to words(neck), expect = said(
                "layers" to words(asked.map { (id, face, whole) ->
                    val box = own.layer(id)?.pic.takeIf { whole == "true" }
                    val posed = try { ChessyWarp.pose(own, id, box, f, face, pose) } catch (e: IndexOutOfBoundsException) { null }
                    if (posed == null) "threw" else posed.run {
                        // sized as the closed smile is, now and then
                        if (id == "face") { sizeX = 633.5f; sizeK = .89f; sizeDy = -5f }
                        points.forEachIndexed { i, (x, y) -> ChessyWarp.place(x, y, posed, f, own.sphere, neck[0], neck[1], out, 2 * i + 1) }
                        "${many(off, rigid, ax, ay, swingX, swingY, rootStart, rootLen, rot, rcx, rcy, bobShare)}|" + many(out.copyOfRange(1, out.size)).let { if (id == "bow-lo" || id == "bell") it else sha(it) }
                    }
                }),
                "shade" to words(points.map { (x, y) -> ChessyWarp.shade(x, y, f, own.sphere) }),
            )))
        }
    }

    // ---- chessy-moods -------------------------------------------------------------------------------------------------

    private fun mood(m: ChessyMood) = m.run { many(eyeL, eyeR, lips, brows, browTilt, browLiftL, browLiftR, ears, follows, restX, restY, blinkRate, breathPeriod, breathDepth, openL, openR, blinks, lidOf(eyeL), lidOf(eyeR), ChessyFaces.ofMood(m)) }
    private fun p(x: Pair<Float, Float>) = many(x.first, x.second)

    private fun moods(): List<ParityCase> = buildList {
        add(case("her twenty moods", "moods", expect = words(Expression.entries.map { mood(ChessyMoods.of(it)) })))
        add(case("its numbers", "constants", expect = ChessyMarks.run {
            said(
                "UNIT" to UNIT, "MOUTH_X" to MOUTH_X, "MOUTH_Y" to MOUTH_Y, "MARK_X" to MARK_X, "MARK_Y" to MARK_Y, "NOTE_X" to NOTE_X, "NOTE_Y" to NOTE_Y, "SWEAT_X" to SWEAT_X, "SWEAT_Y" to SWEAT_Y, "ZZZ_X" to ZZZ_X, "ZZZ_Y" to ZZZ_Y,
                "points" to words((listOf(EYE_L, EYE_R, BLUSH_L, BLUSH_R, STAR_FROM, STAR_TO) + DOTS + HEARTS).map(::p)), "SPARKS" to words(SPARKS.map { many(it) }),
                "FADE" to ChessyMoodBlend.FADE, "W" to ChessyMoodBlend.W, "Z" to ChessyMoodBlend.Z,
            )
        }))
        // eyes and lips no mood puts together: which whole face, and whether they blink
        add(case("made-up moods", "eyes", expect = words(ChessyEye.entries.flatMap { l -> ChessyEye.entries.flatMap { r -> ChessyLips.entries.map { m -> ChessyMood(l, r, m) } } }.map { "${it.eyeL} ${it.eyeR} ${it.lips} ${ChessyFaces.ofMood(it)} ${it.blinks}" })))
        for (run in 1..24) {
            val r = SplitMix(78_900L + run)
            val still = run % 8 == 0
            val first = Expression.entries[(run - 1) % 20]
            val todo = listOf(listOf("show", first.name)) + List(260) {
                when (r.below(45)) {
                    0 -> listOf("show", Expression.entries[r.below(20)].name)
                    1 -> listOf("show", first.name)
                    2 -> if (run % 8 == 7) listOf("still", "${r.below(3) == 0}") else listOf("step", "0.0")
                    else -> listOf("step", "${listOf(.0166667f, .0166667f, .033f, .065f, .115f, .2f, .16f)[r.below(7)]}")
                }
            }
            val m = ChessyMarks(still)
            add(case("her marks, run $run", "marks", "still" to JsonPrimitive(still), "steps" to steps(todo), expect = words(todo.mapIndexed { i, w ->
                when (w[0]) { "show" -> m.show(Expression.valueOf(w[1])); "still" -> m.still = w[1] == "true"; else -> m.step(w[1].toFloat()) }
                val whole = m.run { "${many(bx, by, rot, sx, sy)}|${marks(fx)}|${marks(top)}" }
                "${m.busy} " + if (i % 40 == 25) whole else sha(whole)
            })))
        }
        for (run in 1..16) {
            val r = SplitMix(79_000L + run)
            val still = run % 8 == 0
            val todo = (if (run % 2 == 0) emptyList() else listOf(listOf("step", "0.05"))) + List(160) {
                when (r.below(if (run % 3 == 0) 5 else 18)) {
                    0 -> listOf("show", Expression.entries[r.below(20)].name)
                    else -> listOf("step", "${listOf(.0166667f, .0166667f, .02f, .033f, .065f, .06f, .3f, 0f)[r.below(8)]}")
                }
            }
            val b = ChessyMoodBlend(still)
            add(case("from one mood to the next, run $run", "blend", "still" to JsonPrimitive(still), "steps" to steps(todo), expect = words(todo.mapIndexed { i, w ->
                if (w[0] == "show") b.show(Expression.valueOf(w[1])) else b.step(w[1].toFloat())
                val whole = b.run { many(showing, mix, fromAlpha, toAlpha, browTilt, browLiftL, browLiftR, ears, openL, openR) + "|" + mood(from) + "|" + mood(to) }
                "${b.busy} " + if (i % 30 == 12) whole else sha(whole)
            })))
        }
    }

    // ---- chessy-words -------------------------------------------------------------------------------------------------

    private val lines = listOf(
        "", "Hello", "Hello (\u2267\u25bd\u2266) again", "Two \u0e05^\u2022\ufecc\u2022^\u0e05 and \u2661", "\u2661\u2661", "a\n(\u2256\u203f\u2256)\u2661 b", "(plain) words (here)", "a (\u30fb_\u30fb ) b", "No space(\u2267\u25bd\u2266)", "\u2661(\u02f6\u1d54 \u1d55 \u1d54\u02f6)", "(\u2267\u25bd\u2266)(\u2267\u25bd\u2266)", " \u2661", "\n\u2727 x",
        "\u227d^\u2022\u2a4a\u2022^\u227c", "\u0e05 \u0e05", "\ud83c\udccf cards (\ud83c\udccf)", "(\uff08\u03c9\uff09)", "\uff08\uff40\u3078\u00b4\uff09!", "one two \u2727 three", "a  \u2661", "(\u2256\n\u2256)", "word\u2661word", "(a\u00e9b)\u2261", "()", "(\u00e9)", "(\u2267\u25bd\u2266) \u2661", "x (\u2267\u25bd\u2266)y",
    )
    private val typed = listOf(" ", "\n", "\u2661", "\u2727", "(", ")", "\uff08", "\uff09", "(\u2267\u25bd\u2266)", "\u0e05", "\u227d", "\u227c", "\u2261", "\ud83c\udccf", "\u00e9", "word")

    private fun worded(): List<ParityCase> = buildList {
        val commands = listOf("/chessy", " /Chessy\n", "/takeover", "/catmode", "/CATMODE", "/ai", "/", "", "chessy", "/chessy please", "//ai", "/a\u0130", "\u001c/ai\u001c", "\u0085/ai", "/ ai", "/ta\u212ae", "/ta\u212aeover")
        add(case("what is typed to the app", "commands", "said" to words(commands), expect = said("name" to CHESSY_NAME, "words" to words(SlashCommand.entries.map { "$it ${it.word}" }), "parsed" to words(commands.map { SlashCommand.parse(it) }))))
        val gates = listOf(true, false).flatMap { on -> listOf(true, false).flatMap { busy -> listOf("none", "seen", "x").flatMap { t -> listOf(0, 4, 5, 6).map { listOf("$on", "$busy", t, "$it") } } } }
        add(case("when she breaks in", "gate", "asked" to steps(gates), expect = said("USES" to TakeoverGate.USES, "due" to words(gates.map { (on, busy, t, n) -> TakeoverGate.due(AiPrefs(enabled = on == "true", takeover = t, uses = n.toInt()), busy == "true") }))))
        val said = lines + listOf("a\u2661", "a \u2661", "\u2661", "\u2661a") + ParityStir.texts("chessy-typed", lines, typed)
        for ((i, group) in said.chunked(40).withIndex()) {
            add(case("how her words are set ${i + 1}", "typed", "said" to words(group), expect = words(group.map { t ->
                val l = ChessyType.layout(t)
                "${l.text}|${l.ends.toList()}|${l.units}|${listOf(-1, 0, 1, 3, 500).map(l::typedTo)}|${ChessyType.units(t)}|${ChessyType.isKaomoji(t)}"
            })))
        }
        add(case("her line in chrome", "line", expect = ChessyLine.run {
            said("numbers" to words(listOf(NAME, PROMPT, SHORT_PROMPT, CARET, SPOKEN)), "lines" to words(Expression.entries.flatMap { listOf(of(it), line(it), line(it, true)) }))
        }))
        add(case("her voice", "voice", expect = ChessyVoice.run {
            val keys = listOf(AI, CHESSY, CHESSY_CAT, "later")
            said(
                "keys" to words(listOf("ai", "chessy", "", "Chessy").flatMap { p -> listOf(true, false).map { key(p, it) } }), "sections" to words(keys.map { held(section(it)) }),
                "switched" to words(keys.flatMap { k -> listOf("Ai", "Mochi").map { held(switched(k, it)) } }), "WHO" to held(WHO), "CAT" to held(CAT),
            )
        }))
    }

    // ---- chessy-crew --------------------------------------------------------------------------------------------------

    private val tools = listOf(
        "search_cards", "show_in_pool", "resolve_cards", "card_info", "edit_deck", "new_deck", "open_deck", "rename_deck", "save_deck", "validate_deck", "get_deck", "set_groups", "undo", "import_deck", "export_deck", "list_decks", "delete_deck", "list_webs", "get_web",
        "create_web", "add_deck_to_web", "set_web_entry", "set_web_notes", "remove_from_web", "delete_web", "get_siding", "set_siding_plan", "present_state", "present_edit", "present_view", "navigate", "set_setting", "get_settings", "run_action", "calculate", "",
    )

    private fun crew(): List<ParityCase> = buildList {
        add(case("its numbers", "constants", expect = ChessyPoint.run { said("spots" to words(listOf(DECK, POOL, INSPECTOR, GROUPS, UNDO, IMPORT, EXPORT, BAR)), "plan" to ChessyCrewPlan.run { many(MAX, LINGER_MS, BLINK_MS) }) }))
        val inputs = listOf("-", "{}", "{\"page\":\"Decks\"}", "{\"page\":null}", "{\"page\":7}", "{\"page\":true}", "{\"page\":[\"a\"]}", "{\"page\":{}}", "{\"Page\":\"x\"}", "{\"page\":\"\u0130X\"}", "{\"page\":\"\"}")
        val asked = tools.map { listOf(it, "-") } + inputs.map { listOf("navigate", it) } + listOf(listOf("undo", inputs[2]))
        add(case("where a tool points", "spots", "asked" to steps(asked), expect = words(asked.map { (t, i) -> ChessyPoint.spotsFor(t, if (i == "-") null else Json.parseToJsonElement(i) as JsonObject) })))
        fun box(b: Box) = b.run { many(l, t, this.r, this.b) }
        val r = SplitMix(79_100)
        val placed = List(320) { i ->
            val w = listOf(1366f, 1920f, 360f, 900f)[r.below(4)]
            val h = listOf(700f, 1080f, 640f, 300f)[r.below(4)]
            val l = number(r, -40f, w)
            val t = number(r, -40f, h)
            val wide = i % 7 == 0
            val target = if (wide) listOf(0f, 0f, w, h) else listOf(l, t, l + number(r, 0f, w * .7f), t + number(r, 0f, h * .7f))
            val size = listOf(132f, 104f, 200f, 60f)[r.below(4)]
            val gap = listOf(12f, 0f, 30f)[r.below(3)]
            val taken = List(r.below(5)) { val x = number(r, 0f, w); val y = number(r, 0f, h); if (wide) listOf(target[2] - gap - size + r.below(9), y / 4, target[2], y / 4 + size) else listOf(x, y, x + size, y + size) }
            (target + listOf(0f, 0f, w, h, size, gap) + taken.flatten())
        } + listOf(listOf(100f, 100f, 200f, 200f, 0f, 0f, 300f, 300f, 60f, -20f), listOf(150f, 90f, 200f, 140f, 60f, 30f, 260f, 190f, 40f, 4f), listOf(110f, 90f, 160f, 140f, 60f, 30f, 180f, 260f, 40f, 4f), listOf(110f, 130f, 160f, 180f, 90f, 30f, 180f, 190f, 40f, 4f), listOf(100f, 100f, 200f, 200f, 0f, 0f, 300f, 300f, 88f, 12f), listOf(100f, 100f, 200f, 200f, 0f, 0f, 300f, 300f, 88.1f, 12f), listOf(100f, 100f, 200f, 200f, 0f, 0f, 300f, 300f, 88f, 12f, 212f, 106f, 300f, 194f), listOf(100f, 100f, 200f, 200f, 0f, 0f, 300f, 300f, 88f, 12f, 299.9f, 106f, 400f, 194f))
        add(case("where a copy stands", "place", "asked" to steps(placed), expect = words(placed.map { w ->
            fun b(i: Int) = Box(w[i], w[i + 1], w[i + 2], w[i + 3])
            val taken = (10 until w.size step 4).map(::b)
            ChessyPlace.place(b(0), b(4), w[8], w[9], taken).run { "${box(at)} $side" }
        })))
        val boxes = List(40) { List(8) { number(r, -50f, 50f) } } + listOf(listOf(0f, 0f, 1f, 1f, 1f, 0f, 2f, 1f), listOf(0f, 0f, 1f, 1f, 0f, 1f, 1f, 2f), listOf(0f, 0f, 1f, 1f, .5f, .5f, .6f, .6f))
        add(case("boxes", "boxes", "asked" to steps(boxes), expect = words(boxes.map { w -> val a = Box(w[0], w[1], w[2], w[3]); val b = Box(w[4], w[5], w[6], w[7]); a.run { "${many(this.w, h, cx, cy, overlaps(b), b.overlaps(a))} ${box(grown(w[2] + 1f))}" } })))
        val nows = listOf(0L, 100L, 219L, 220L, 221L, 1000L, 3279L, 3280L, 3281L, 3400L, 3499L, 3500L, 3501L, 9000L, -5L, 3_000_000_000_000L)
        val lives = nows.flatMap { now -> listOf(listOf("$now", "0", "-"), listOf("$now", "0", "3500"), listOf("$now", "100", "3500"), listOf("$now", "1000", "1100"), listOf("$now", "-7000000000000", "-")) }
        add(case("how long a copy lives", "lives", "asked" to steps(lives), expect = words(lives.map { (now, came, goes) ->
            val n = now.toLong(); val c = came.toLong(); val g = goes.toLongOrNull()
            ChessyCrewPlan.run { "${shown(n, c, g)} ${blinking(n, c, g)} ${nextBlink(n, c, g)} ${nextBlink(n, c, g, true)} ${leaves(n)}" }
        })))
    }
}
