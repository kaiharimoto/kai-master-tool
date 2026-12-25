package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.duel.DuelRandom
import com.kaiharimoto.mastertool.core.parity.ParityPresent.answered
import com.kaiharimoto.mastertool.core.parity.ParityPresent.EVERY
import com.kaiharimoto.mastertool.core.parity.ParityPresent.ask
import com.kaiharimoto.mastertool.core.parity.ParityPresent.doc
import com.kaiharimoto.mastertool.core.parity.ParityPresent.strings
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.ProfileOrigin
import com.kaiharimoto.mastertool.core.present.Slide
import com.kaiharimoto.mastertool.core.present.play.Cursor
import com.kaiharimoto.mastertool.core.present.record.CameraFit
import com.kaiharimoto.mastertool.core.present.record.CameraNames
import com.kaiharimoto.mastertool.core.present.record.Chapters
import com.kaiharimoto.mastertool.core.present.record.EncoderPick
import com.kaiharimoto.mastertool.core.present.record.PresenterView
import com.kaiharimoto.mastertool.core.present.record.RecordPrefs
import com.kaiharimoto.mastertool.core.present.record.RenderPlan
import com.kaiharimoto.mastertool.core.present.record.SyntheticCamera
import com.kaiharimoto.mastertool.core.present.record.Take
import com.kaiharimoto.mastertool.core.present.record.TakeCodec
import com.kaiharimoto.mastertool.core.present.record.TakeEvent
import com.kaiharimoto.mastertool.core.present.record.TakeLog
import com.kaiharimoto.mastertool.core.present.record.TakeNames
import com.kaiharimoto.mastertool.core.present.record.TakePaths
import com.kaiharimoto.mastertool.core.present.record.TakeRate
import com.kaiharimoto.mastertool.core.present.record.TakeState
import com.kaiharimoto.mastertool.core.present.record.TakeTimeline
import com.kaiharimoto.mastertool.core.present.record.Wav
import com.kaiharimoto.mastertool.core.present.record.Yuv420
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R7.7a, a take (core/present/record), as far as it is logic: no camera, microphone, encoder or file.
 *
 * take-log: a take's file, every property given each kind of value and the shapes older builds wrote; its clock; its events
 * written as a show goes and replayed at every moment, frame by frame and alone, with the same frames; the chapters; and
 * where takes live, which neither sync nor a backup reaches.
 * take-media: the camera's picture cropped to its zone, the cameras a system prints, the encoder chosen, a frame's pixels
 * turned to an encoder's, a WAV's header, the camera that is not there, and how a take's pictures are judged.
 *
 * A picture is held by the SHA-256 of its bytes. Every camera's name is made up.
 */
internal object ParityTakes {
    fun lanes(): List<ParityLane> = listOf(
        ParityLane("take-log", "com.kaiharimoto.mastertool.core.present.record: Take, TakeCodec, TakeTimeline, TakeLog, RenderPlan, Chapters, TakePaths, TakeNames, RecordPrefs", log()),
        ParityLane("take-media", "com.kaiharimoto.mastertool.core.present.record: CameraFit, CameraNames, EncoderPick, Yuv420, Wav, SyntheticCamera, TakeRate", media()),
    )

    // ---- take-log -----------------------------------------------------------------------------------------------------

    private val constants = listOf(
        TakeEvent.GO, TakeEvent.OVERVIEW, TakeEvent.OVERVIEW_OFF, TakeEvent.BLANK, TakeEvent.LASER, TakeEvent.LASER_OFF, TakeEvent.INK_START, TakeEvent.INK, TakeEvent.INK_CLEAR, TakeEvent.MARK, TakeEvent.MIC_OFF, TakeEvent.MIC_ON, TakeEvent.LEFT,
        Take.FILE, Take.PRESENTATION, Take.CAMERA, Take.CAMERA_FRAMES, Take.AUDIO, TakeLog.LASER_MS.toString(), Chapters.MIN_MS.toString(), Chapters.MIN_COUNT.toString(), TakePaths.FOLDER, TakeNames.TAKEN,
    )

    private fun line(e: TakeEvent): String = "${e.at} ${e.kind} ${e.slide}:${e.step} ${e.x},${e.y} '${e.text}'"

    private fun line(ink: List<List<Pair<Float, Float>>>): String = ink.joinToString("|") { s -> s.joinToString(";") { "${it.first},${it.second}" } }

    private fun line(s: TakeState): String =
        "${s.cursor.slide}:${s.cursor.step} from ${s.from?.let { "${it.slide}:${it.step}" }} ${s.since} ${s.back} ${s.overview} ${s.overviewSince} ${s.blank} ${s.laser?.let { "${it.first},${it.second}" }} [${line(s.ink)}]"

    private fun take(events: List<TakeEvent>, ms: Long, fps: Int = 30) = Take("t", "p", events = events, durationMs = ms, fps = fps)

    private fun reread(text: String?) = TakeCodec.decode(text)?.let { JsonPrimitive(TakeCodec.encode(it)) } ?: JsonNull

    /** Shows gone through, each a list of looks: `ms slide:build overview blank laser ink`. */
    private val shows: List<Pair<String, List<Pair<Long, PresenterView>>>> = run {
        val a = 1f to 2f
        val b = 3f to 4f
        val c = 5f to 6f
        fun v(slide: Int, step: Int = 0, over: Boolean = false, blank: String? = null, laser: Pair<Float, Float>? = null, ink: List<List<Pair<Float, Float>>> = emptyList()) = PresenterView(Cursor(slide, step), over, blank, laser, ink)
        val random = DuelRandom.forEntry(15, 0)
        val drawn = List(8) { n ->
            var at = 0L
            var now = v(0)
            "drawn ${n + 1}" to List(40) {
                at += random.nextInt(60)
                now = when (random.nextInt(9)) {
                    0 -> now.copy(cursor = Cursor(random.nextInt(4), random.nextInt(3)), ink = if (random.nextInt(3) == 0) now.ink else emptyList())
                    1 -> now.copy(overview = !now.overview)
                    2 -> now.copy(blank = listOf(null, "B", "W", "")[random.nextInt(4)])
                    3, 4 -> now.copy(laser = random.nextInt(1920).toFloat() to random.nextInt(1080).toFloat())
                    5 -> now.copy(laser = null)
                    6 -> now.copy(ink = now.ink + listOf(listOf(random.nextInt(50).toFloat() to 1f)))
                    7 -> now.copy(ink = if (now.ink.isEmpty()) now.ink else now.ink.dropLast(1) + listOf(now.ink.last() + (random.nextInt(50).toFloat() to 2f)))
                    else -> now.copy(ink = now.ink.dropLast(random.nextInt(2)))
                }
                at to now
            }
        }
        listOf(
            "a first look at everything" to listOf(40L to v(2, 1, true, "B", a, listOf(listOf(a, b), emptyList(), listOf(c)))), "nothing changes" to listOf(0L to v(0), 100L to v(0), 200L to v(0)),
            "forward and back" to listOf(0L to v(0), 100L to v(0, 1), 200L to v(1), 300L to v(0, 2), 400L to v(0, 1), 500L to v(3)), "the deck shown and put away" to listOf(0L to v(0), 5L to v(0, 0, true), 6L to v(1, 0, true), 9L to v(1)),
            "blanks" to listOf(0L to v(0), 10L to v(0, blank = "B"), 20L to v(0, blank = "W"), 30L to v(0), 40L to v(0, blank = "")),
            "the laser, held to its pace" to listOf(0L to v(0), 10L to v(0, laser = a), 20L to v(0, laser = b), 42L to v(0, laser = c), 43L to v(0, laser = c), 80L to v(0, laser = 5.5f to 6f), 90L to v(0, laser = 6f to 6f), 100L to v(0), 101L to v(0, laser = a), 140L to v(0, laser = -0f to 0f), 180L to v(0, laser = 0f to 0f)),
            "a laser one point on" to listOf(0L to v(0, laser = 10f to 10f), 50L to v(0, laser = 11f to 10f), 100L to v(0, laser = 11f to 11f), 150L to v(0, laser = 11.5f to 11.5f)),
            "a stroke that grows" to listOf(0L to v(0), 10L to v(0, ink = listOf(listOf(a))), 20L to v(0, ink = listOf(listOf(a, b, c))), 30L to v(0, ink = listOf(listOf(a, b, c), listOf(b))), 40L to v(0, ink = listOf(listOf(a, b, c), listOf(b, a), listOf(c, c)))),
            "ink rubbed out and changed" to listOf(0L to v(0, ink = listOf(listOf(a), listOf(b))), 10L to v(0, ink = listOf(listOf(a))), 20L to v(0, ink = listOf(listOf(b))), 30L to v(0, ink = listOf(listOf(b), listOf(c))), 40L to v(0, ink = listOf(listOf(a), listOf(c, a))), 50L to v(0)),
            "ink across a move" to listOf(0L to v(0, ink = listOf(listOf(a))), 10L to v(1, ink = listOf(listOf(a))), 20L to v(2, ink = listOf(listOf(a, b))), 30L to v(2, 1, ink = listOf(listOf(a, b, c))), 40L to v(3)),
            "ink of a zero below nothing" to listOf(0L to v(0, ink = listOf(listOf(0f to 0f))), 10L to v(0, ink = listOf(listOf(-0f to 0f))), 20L to v(0, ink = listOf(listOf(Float.NaN to 0f))), 30L to v(0, ink = listOf(listOf(Float.NaN to 0f)))),
        ) + drawn
    }

    private fun log(): List<ParityCase> = buildList {
        add(ParityCase("constants", ask("constants"), strings(constants)))
        // The file: each property given each kind of value.
        val values = listOf("null", "\"\"", "\"word\"", "word", "7", "-0.0", "2.5", "\"3\"", "1e3", "1e99", "NaN", "true", "\"false\"", "[]", "{}", "0", "1", "30", """[{"at":1,"kind":"LATER","x":3}]""", """[{"at":1}]""")
        val takes = listOf("id", "presentationId", "name", "startedAt", "durationMs", "events", "camera", "audio", "cameraOffsetMs", "fps", "rendered", "version", "finished", "renderedCodec", "renderedAt", "mirror", "later")
        val events = listOf("at", "kind", "slide", "step", "x", "y", "text", "later")
        fun shape(name: String, needs: List<String>, keys: List<String>, round: (String) -> String) {
            for (key in keys) {
                val rest = needs.filter { it != key }.joinToString("") { ",\"$it\":${if (it == "at") "5" else "\"q\""}" }
                val file = round("{\"$key\":<>$rest}")
                val without = round("{${rest.removePrefix(",")}}")
                add(ParityCase("$name.$key", ask("property") { put("file", file); put("without", without); put("values", strings(values)) }, buildJsonObject {
                    put("without", reread(without)); put("read", buildJsonArray { values.forEach { add(reread(file.replace("<>", it))) } })
                }))
            }
        }
        shape("Take", listOf("id", "presentationId"), takes) { it }
        shape("TakeEvent", listOf("at", "kind"), events) { """{"id":"t","presentationId":"p","events":[$it]}""" }
        val one = Take("t", "p", events = listOf(TakeEvent(5, "GO")))
        add(ParityCase("every default", ask("defaults") { put("take", TakeCodec.encode(one)) }, JsonPrimitive(EVERY.encodeToString(Take.serializer(), one))))
        val files = listOf(
            null, "", "{", "[]", "{}", """{"id":"t2","presentationId":"p1","finished":false,"events":[{"at":0,"kind":"GO"}]}""",
            """{"id":"t1760000000000","presentationId":"p1","name":"Take 1","startedAt":1760000000000,"durationMs":45000,
            "events":[{"at":0,"kind":"GO"},{"at":12000,"kind":"GO","slide":1},{"at":13000,"kind":"LASER","x":640.0,"y":360.0},{"at":14000,"kind":"LASER_OFF"},{"at":20000,"kind":"MARK","text":"The engine"}],
            "camera":"camera.mkv","audio":"audio.wav","rendered":"Take 1.webm","renderedCodec":"libvpx-vp9","renderedAt":1760000100000}""",
            """{"id":"t1790000000000","presentationId":"p1","name":"Take 2","startedAt":1790000000000,"durationMs":2300,"events":[{"at":0,"kind":"GO"},{"at":1100,"kind":"GO","slide":1}],"camera":"camera.frames","audio":"audio.wav",
            "rendered":"Take 2.mp4","renderedCodec":"h264_mediacodec","renderedAt":1790000060000,"mirror":false,"cameraOffsetMs":-3,"fps":60,"version":2}""",
        )
        for (some in listOf(files) + ParityStir.documents("takes", files.filterNotNull()).map { listOf(it) }) add(ParityCase("files", ask("files") { put("files", strings(some)) }, buildJsonArray { some.forEach { add(reread(it)) } }))
        for ((name, views) in shows) {
            val log = TakeLog()
            views.forEachIndexed { i, (at, view) -> log.observe(at, view); if (i == 1) log.mark(at + 1, "Here") }
            val end = views.last().first
            val moments = (views.flatMap { listOf(it.first - 1, it.first) } + (end + 50) + 0L).distinct().sorted()
            add(ParityCase("a show, $name", ask("show") { put("views", strings(views.map { (at, v) -> "$at ${v.cursor.slide}:${v.cursor.step} ${v.overview} ${v.blank ?: "-"} ${v.laser?.let { "${it.first},${it.second}" } ?: "-"} ${line(v.ink)}" })) }, buildJsonObject {
                put("events", strings(log.events.map(::line)))
                put("states", strings(moments.map { "$it: ${line(TakeTimeline.stateAt(log.events, it))}" }))
                put("slides", strings(TakeTimeline.slides(log.events).map { "${it.first}:${it.second}" }))
            }))
            // A point that is no number is not one a file can hold.
            if (log.events.any { it.x.isNaN() }) continue
            // Replayed as a video: walked, and each frame alone, are the same frames.
            for (fps in listOf(30, 24)) {
                val t = take(log.events, end + 40, fps)
                val walked = RenderPlan.walk(t).toList()
                check(walked == walked.indices.map { RenderPlan.frame(t, it) }) { "Kotlin's own frames differ" }
                add(ParityCase("$name, at $fps a second", ask("frames") { put("take", TakeCodec.encode(t)) }, strings(walked.map { "${it.n} ${it.atMs} ${it.sinceMove} ${it.sinceOverview} ${line(it.state)}" })))
            }
        }
        // Another app has the microphone (B993): written as it changes, and said of the take. `+` it takes it, `-` it is let go of.
        val looks = listOf(
            "never" to "", "never, and said so" to "0- 5-", "once" to "12000+ 40000-", "twice said" to "12000+ 13000+ 40000- 41000-", "to the end" to "90000+", "from the start" to "0+ 1500-",
            "within a second" to "12000+ 12400-", "for no time" to "12000+ 12000-", "two" to "1000+ 2000- 61000+ 62000-", "three, the last to the end" to "1000+ 2000- 3000+ 4000- 5000+", "past an hour" to "3599000+ 3661000-", "and left" to "12000+ 40000- 99000!", "only left" to "99000!", "past the end" to "200000+",
        )
        for ((name, said) in looks) {
            val log = TakeLog()
            for (one in said.split(" ").filter { it.isNotEmpty() }) one.dropLast(1).toLong().let { at -> if (one.last() == '!') log.left(at) else log.silenced(at, one.last() == '+') }
            add(ParityCase("no sound, $name", ask("silent") { put("said", said) }, buildJsonObject {
                put("events", strings(log.events.map(::line)))
                put("read", buildJsonArray { for (ms in listOf(100_000L, 4_000_000L, 0L)) add(strings(TakeTimeline.silences(log.events, ms).map { "${it.first}-${it.second}" } + TakeNames.told(log.events, ms))) })
            }))
        }
        // As a file may hold them: in no order, let go of and never taken.
        val stray = listOf(TakeEvent(5000, "MIC_ON"), TakeEvent(9000, "MIC_OFF"), TakeEvent(7000, "MIC_ON"), TakeEvent(8000, "MIC_OFF"), TakeEvent(8500, "MIC_OFF"), TakeEvent(9000, "MIC_ON"))
        add(ParityCase("no sound, in no order", ask("stray") { put("take", TakeCodec.encode(take(stray, 10_000))) }, strings(TakeTimeline.silences(stray, 10_000).map { "${it.first}-${it.second}" } + TakeNames.told(stray, 10_000))))
        // Events out of order, unknown, and at one moment.
        val odd = listOf(TakeEvent(50, "GO", 2, 1), TakeEvent(10, "GO", 1), TakeEvent(10, "INK", x = 1f, y = 1f), TakeEvent(10, "INK", x = 2f, y = 1f), TakeEvent(20, "LATER", 9), TakeEvent(20, "OVERVIEW_OFF"), TakeEvent(30, "OVERVIEW"), TakeEvent(40, "OVERVIEW"), TakeEvent(45, "BLANK", text = " "), TakeEvent(-5, "GO", 3), TakeEvent(50, "GO", 2, 1), TakeEvent(60, "GO", 2), TakeEvent(61, "INK_CLEAR"))
        for (from in listOf(Cursor(0), Cursor(3, 1))) add(ParityCase("events in no order, from ${from.slide}:${from.step}", ask("odd") { put("take", TakeCodec.encode(take(odd, 100))); put("slide", from.slide); put("step", from.step) }, buildJsonObject {
            put("walk", strings(RenderPlan.walk(take(odd, 100), 60, from).map { "${it.n} ${line(it.state)}" }.toList()))
            put("states", strings(listOf(-10L, 0L, 10L, 29L, 50L, 100L).map { line(TakeTimeline.stateAt(odd, it, from)) }))
            put("slides", strings(TakeTimeline.slides(odd, from.slide).map { "${it.first}:${it.second}" }))
        }))
        val lengths = listOf(0L to 30, 1L to 30, 33L to 30, 34L to 30, 1000L to 30, 1001L to 60, -50L to 30, 45_000L to 24, 100L to 0, 100L to -30, 3_600_000L to 60, 100_000_000_000L to 60, Long.MAX_VALUE to 2)
        add(ParityCase("frames and their moments", ask("arithmetic") { put("lengths", strings(lengths.map { "${it.first} ${it.second}" })) }, buildJsonArray {
            for ((ms, fps) in lengths) add(buildJsonObject {
                put("frames", TakeTimeline.frames(ms, fps)); put("planned", RenderPlan.frames(take(emptyList(), ms, 7), fps))
                put("ms", answered { strings(listOf(0, 1, 29, 100_000, -3).map { TakeTimeline.msOf(it, fps).toString() }) })
                put("samples", answered { strings(listOf(0, 1, 29, 1_000_000, Int.MAX_VALUE).map { RenderPlan.samplesThrough(it, fps, 48_000).toString() }) })
                put("length", answered { JsonPrimitive(RenderPlan.lengthMs(90, fps)) })
                put("one", answered { JsonPrimitive(RenderPlan.frame(take(emptyList(), ms), 3, fps).atMs) })
                put("walks", answered { JsonPrimitive(RenderPlan.walk(take(emptyList(), ms), fps).take(3).toList().size) })
            })
        }))
        val stamps = listOf(emptyList(), listOf(0L), listOf(10L, 43L, 76L, 76L, 200L))
        val asked = listOf(-1L, 0L, 9L, 10L, 42L, 43L, 76L, 199L, 200L, 9999L)
        add(ParityCase("the camera's frame", ask("camera") { put("stamps", buildJsonArray { stamps.forEach { s -> add(buildJsonArray { s.forEach { add(it) } }) } }); put("asked", buildJsonArray { asked.forEach { add(it) } }) }, buildJsonObject {
            put("frame", strings(stamps.map { s -> asked.joinToString(" ") { RenderPlan.cameraFrame(s, it).toString() } }))
            put("advance", asked.joinToString("") { if (RenderPlan.advanceCamera(43, it)) "1" else "0" }); put("none", RenderPlan.advanceCamera(null, 5))
        }))
        // Chapters.
        val p = Presentation("p", "n", slides = listOf(Slide("a", "Opening"), Slide("b", " The engine "), Slide("c", "x", section = "Siding"), Slide("d", "x", section = "  "), Slide("e", "", layout = "END_CARD"), Slide("f"), Slide("g", "The engine"), Slide("h", "Bye", layout = "END_CARD")))
        fun go(vararg at: Pair<Int, Int>) = at.map { TakeEvent(it.first * 1000L, "GO", it.second) }
        val goes = listOf(
            "three" to go(0 to 0, 20 to 1, 40 to 2, 60 to 4), "two" to go(0 to 0, 20 to 1), "nothing" to emptyList(), "one passed through" to go(0 to 0, 20 to 1, 25 to 2, 50 to 7, 70 to 4), "the first short" to go(0 to 0, 5 to 1, 30 to 2, 50 to 4),
            "a late start" to go(0 to 5, 15 to 0, 30 to 1, 50 to 2), "an early start" to go(0 to 5, 4 to 0, 30 to 1, 50 to 2), "the same again" to go(0 to 0, 12 to 1, 30 to 6, 45 to 2, 60 to 99, 70 to 2, 85 to 7), "a short last" to go(0 to 0, 20 to 1, 40 to 2, 95 to 4),
            "marks" to go(0 to 0, 40 to 1) + TakeEvent(20_000, "MARK", text = " A mark ") + TakeEvent(60_000, "MARK", text = " ") + TakeEvent(40_000, "MARK", text = "Tied") + TakeEvent(75_000, "MARK", text = "Last"),
            "shorts in a row" to go(0 to 0, 3 to 1, 6 to 2, 9 to 7, 12 to 0, 24 to 1, 40 to 2), "one name either side of a short" to go(0 to 0, 20 to 1, 35 to 2, 40 to 6, 60 to 7), "exactly ten" to go(0 to 0, 10 to 1, 20 to 2, 90 to 4), "an hour exactly" to go(0 to 0, 1800 to 1, 3600 to 2), "over an hour" to go(0 to 0, 1800 to 1, 3600 to 2, 3700 to 4),
        )
        val untitled = p.copy(slides = listOf(Slide("n")) + p.slides)
        for ((name, events) in listOf(
            "a first with no name, long" to go(0 to 0, 15 to 1, 30 to 2, 50 to 3), "a first with no name, short" to go(0 to 0, 4 to 1, 30 to 2, 50 to 3), "a first with no name, ten seconds" to go(0 to 0, 10 to 1, 30 to 2, 50 to 3),
            "marks between slides" to go(0 to 1, 60 to 2) + TakeEvent(20_000, "MARK", text = "One") + TakeEvent(40_000, "MARK", text = "Two"),
        )) add(ParityCase("chapters, $name", ask("chapters") { put("doc", doc(untitled)); put("take", TakeCodec.encode(take(events, 100_000))) }, buildJsonArray {
            for (ms in listOf(100_000L, 99_999L, 4_000_000L, 0L)) add(Chapters.of(untitled, events, ms).let { it.joinToString("; ") { c -> "${c.atMs} ${c.title}" } + "\n" + Chapters.text(it) })
        }))
        for ((name, events) in goes) add(ParityCase("chapters, $name", ask("chapters") { put("doc", doc(p)); put("take", TakeCodec.encode(take(events, 100_000))) }, buildJsonArray {
            for (ms in listOf(100_000L, 99_999L, 4_000_000L, 0L)) add(Chapters.of(p, events, ms).let { it.joinToString("; ") { c -> "${c.atMs} ${c.title}" } + "\n" + Chapters.text(it) })
        }))
        // A profile's parts are its chapters, whichever of its slides a take comes in on.
        val parts = p.copy(profile = ProfileOrigin("l"), slides = listOf(Slide("a", "Before"), Slide("b", "x", section = "Main Deck"), Slide("c", "y"), Slide("d", "z", section = " "), Slide("e", "Hidden", section = "Hidden", hidden = true), Slide("f", "w", section = " Side Deck "), Slide("g", "v"), Slide("h", "", section = "Closing", layout = "END_CARD")))
        for ((of, talk) in listOf("a profile" to parts, "one of no parts" to parts.copy(slides = parts.slides.map { it.copy(section = null) }), "no profile" to parts.copy(profile = null))) for ((name, events) in goes + listOf(
            "every slide" to go(0 to 0, 15 to 1, 30 to 2, 45 to 3, 60 to 4, 75 to 5, 90 to 6, 105 to 7), "entered halfway, and back" to go(0 to 2, 20 to 6, 40 to 3, 60 to 7, 80 to 5), "a mark inside a part" to go(0 to 1, 40 to 2, 60 to 5) + TakeEvent(20_000, "MARK", text = "Marked"), "past the last" to go(0 to 1, 20 to 99, 40 to 5, 60 to 7),
        )) add(ParityCase("$of's chapters, $name", ask("chapters") { put("doc", doc(talk)); put("take", TakeCodec.encode(take(events, 200_000))) }, buildJsonArray {
            for (ms in listOf(100_000L, 99_999L, 4_000_000L, 0L)) add(Chapters.of(talk, events, ms).let { it.joinToString("; ") { c -> "${c.atMs} ${c.title}" } + "\n" + Chapters.text(it) })
        }))
        val times = listOf(0L, 999L, 1000L, 59_999L, 60_000L, 605_000L, 3_599_999L, 3_600_000L, 36_061_000L)
        val sizes = listOf(0L, 1L, 999L, 1000L, 640_500L, 999_999L, 1_000_000L, 61_999_999L, 999_999_999L, 1_000_000_000L, 1_250_000_000L, 20_000_000_000L)
        add(ParityCase("lengths and sizes", ask("sizes") { put("times", buildJsonArray { times.forEach { add(it) } }); put("sizes", buildJsonArray { sizes.forEach { add(it) } }) }, buildJsonObject {
            put("length", strings(times.map(TakeNames::length))); put("short", strings(times.map { Chapters.stamp(it, false) })); put("long", strings(times.map { Chapters.stamp(it, true) })); put("size", strings(sizes.map(TakeNames::size)))
        }))
        // Where takes live: neither sync nor a backup takes one.
        val places = listOf("p1.json", "p1/media/a.png", "p1/takes/t1/take.json", "p1/takes", "p1/takes/", "/p1/takes/t1/camera.mkv", "p1\\takes\\t1\\audio.wav", "takes", "takes/p1.json", "p1/media/takes/a.png", "p1/Takes/x", "", "/", "p1//takes/x", "p1/takesx/y", "a/b", "//p1/takes//")
        add(ParityCase("a take never travels", ask("syncs") { put("places", strings(places)) }, buildJsonObject {
            put("syncs", places.joinToString("") { if (TakePaths.syncs(it)) "1" else "0" }); put("folder", TakePaths.folder("p1", "t1")); put("syncsFolder", TakePaths.syncs(TakePaths.folder("p1", "t1") + "/" + Take.FILE))
            put("ids", strings(listOf(TakePaths.id(5), TakePaths.id(5, 0), TakePaths.id(5, 2), TakePaths.id(5, -1))))
        }))
        val named = listOf("Take 1", "a/b\\c:d*e?f\"g<h>i|j", "  spaced   out\t\n ", "", " . ", "...", "dots...", "end .", "\u0007bell\u007f\u0085", "\u00a0 \u2003x\u3000y", "x".repeat(79) + " yz", "x".repeat(100), "\ud83d\ude00".repeat(41), "\u00a0")
        add(ParityCase("file names", ask("fileNames") { put("names", strings(named)) }, strings(named.map { TakePaths.fileName(it, "mp4") })))
        val taken = listOf(emptyList(), listOf("Take 1"), listOf("Take 3", "Take 1", "Mine"), listOf(" Take 7\n", "take 9", "Take 8 b", "Take  9", "Take -2"), listOf("Take 99999999999", "Take 2"), listOf("Take 2147483647"), listOf("Take \u0665", "Take 5\u0085", "Take 05"))
        add(ParityCase("the next take's name", ask("names") { put("taken", buildJsonArray { taken.forEach { add(strings(it)) } }) }, strings(taken.map(TakeNames::next))))
        add(ParityCase("what a render and a count in are held to", ask("prefs"), strings(listOf(-1, 0, 3, 10, 11, 30, 59, 60, 61, 120).map { RecordPrefs(fps = it, countdown = it) }.map { "${it.renderFps} ${it.countIn}" })))
    }

    // ---- take-media ---------------------------------------------------------------------------------------------------

    private val mediaConstants = listOf(
        SyntheticCamera.WIDTH.toString(), SyntheticCamera.HEIGHT.toString(), Yuv420.MATRIX, Wav.HEADER.toString(), EncoderPick.MAC, EncoderPick.WINDOWS, EncoderPick.LINUX, EncoderPick.VP9,
        EncoderPick.MEDIACODEC, EncoderPick.NEVER.joinToString(), EncoderPick.AUDIO_RATE.toString(), EncoderPick.AUDIO_BITRATE.toString(), TakeRate.DEAD.toString(), TakeRate.GAP_MS.toString(),
    )

    private fun sha(px: IntArray): String = ParityJson.sha256(SyntheticCamera.bgra(px))

    private fun media(): List<ParityCase> = buildList {
        add(ParityCase("constants", ask("constants"), strings(mediaConstants)))
        val pictures = listOf(1920 to 1080, 640 to 480, 1080 to 1920, 1 to 1, 1279 to 719, 0 to 10, -5 to 10, 10 to 0, 3 to 5000, 33_554_433 to 2)
        val zones = listOf(512f to 288f, 317.44f to 317.44f, 537.6f to 1032f, 0f to 5f, 5f to -1f, 0.001f to 900f, 900f to 0.001f, 16f to 9f)
        add(ParityCase("the camera's picture in its zone", ask("cover") { put("pictures", strings(pictures.map { "${it.first},${it.second}" })); put("zones", strings(zones.map { "${it.first},${it.second}" })) }, buildJsonArray {
            for ((w, h) in pictures) add(answered { strings(zones.map { (zw, zh) -> CameraFit.cover(w, h, zw, zh).joinToString(",") }) })
        }))
        val names = listOf("Mac OS X", "Darwin", "Windows 11", "Linux", "", "MACINTOSH", "WINE", "FreeBSD", "darwin win")
        val codecs = listOf("h264_videotoolbox", "libvpx-vp9", "h264_mf", "h264_nvenc", "h264_qsv", "h264_amf", "h264_mediacodec", "libopenh264", "", "H264")
        add(ParityCase("encoders", ask("encoders") { put("names", strings(names)); put("codecs", strings(codecs)) }, buildJsonObject {
            put("os", strings(names.map(EncoderPick::osOf)))
            put("order", strings((listOf(EncoderPick.MAC, EncoderPick.WINDOWS, EncoderPick.LINUX, "LATER")).map { EncoderPick.order(it).joinToString(" ") }))
            put("pick", strings(codecs.flatMap { c -> listOf(EncoderPick.MAC, EncoderPick.WINDOWS, EncoderPick.LINUX).map { os -> EncoderPick.pick(os) { it == c } } } + EncoderPick.pick(EncoderPick.WINDOWS) { it != "h264_mf" }))
            put("codecs", strings(codecs.map { "${EncoderPick.isH264(it)} ${EncoderPick.container(it)} ${EncoderPick.audioCodec(it)} ${EncoderPick.describe(it)} ${EncoderPick.pixelFormat(it)} ${EncoderPick.options(it)}" }))
            put("bitrate", strings(listOf(Triple(1920, 1080, 30), Triple(1920, 1080, 60), Triple(640, 360, 30), Triple(3840, 2160, 60), Triple(1280, 720, 24), Triple(Int.MAX_VALUE, Int.MAX_VALUE, 2), Triple(0, 0, 0)).map { (w, h, f) -> EncoderPick.bitrate(w, h, f).toString() }))
        }))
        val logs = listOf(
            "", "[dshow @ 0000021a2b3c] \"Desk Eye\" (video)\n[dshow @ 0000021a2b3c]   Alternative name \"@device_pnp_x\"\n[dshow @ 0000021a2b3c] \"Room Ear\" (audio)\n[dshow @ 0x7f] \"Both\" (audio, video)\n[dshow @ 0x7f] \"Pair\" (audio,video)\r\n[dshow @ 0x7f] \"None\" (none)\n[dshow @ 0x7f] \"Desk Eye\" (video)\ndummy: Immediate exit requested",
            "[dshow @ 0x1] DirectShow video devices (some may be both video and audio devices)\n[dshow @ 0x1]  \"Desk Eye\"\n[dshow @ 0x1]     Alternative name \"@device\"\n[dshow @ 0x1] directshow AUDIO devices\n[dshow @ 0x1]  \"Room Ear\"\n[dshow @ 0x1]  \"Desk \"Eye\" Two\"",
            "\"Before any heading\"\n  \"Tagged\" (video)  \nalternative name \"x\" (video)\n\"\" (video)\n\"a\" (video) more\n[other @ zz] \"Kept prefix\" (video)\n\u00a0\"Wide\" (video)",
            "[AVFoundation indev @ 0x7f8] AVFoundation video devices:\n[AVFoundation indev @ 0x7f8] [0] Lid Camera\n[AVFoundation indev @ 0x7f8] [1] Capture screen 0\n[AVFoundation indev @ 0x7f8] [12]  Phone Camera \n[AVFoundation indev @ 0x7f8] avfoundation audio devices:\n[AVFoundation indev @ 0x7f8] [0] Lid Microphone\n: Input/output error",
            "[0] Not yet\nAVFoundation video devices:\n[0] Lid Camera\n[0] Lid Camera\n[x] Not one\n[3]NoSpace\n[4] capture SCREEN 1\n [5] Indented",
        )
        (logs + ParityStir.texts("cameras", logs, listOf("\n", "\"", "(video)", "(audio)", "[0] ", "[12] ", " video devices:\n", "audio devices", "[dshow @ 0x1] ", "\"Eye\"", "Alternative name ", "none", " ", "\r\n", "Capture screen 1", "(audio, video)"))).forEachIndexed { i, log -> add(ParityCase("cameras printed, ${i + 1}", ask("printed") { put("log", log) }, buildJsonObject {
            put("cameras", strings(CameraNames.dshow(log).map { "${it.name} = ${it.input}" })); put("microphones", strings(CameraNames.dshow(log, true).map { "${it.name} = ${it.input}" })); put("mac", strings(CameraNames.avfoundation(log).map { "${it.name} = ${it.input}" }))
        })) }
        val nodes = listOf("video10" to "Later Eye", "video2" to "Desk Eye\n", "video3" to " Desk Eye", "audio" to "Odd", "video0" to " ", "video1" to "", "7" to "Bare")
        add(ParityCase("cameras on Linux", ask("nodes") { put("nodes", buildJsonArray { nodes.forEach { add(strings(listOf(it.first, it.second))) } }) }, buildJsonObject {
            val devices = CameraNames.video4linux(nodes.toMap())
            put("devices", strings(devices.map { "${it.name} = ${it.input}" })); put("choose", strings(listOf(null, "Later Eye", "gone").map { CameraNames.choose(devices, it)?.name })); put("none", CameraNames.choose(emptyList(), "x")?.name)
        }))
        val sizes = listOf(Triple(64, 36, 30), Triple(33, 17, 30), Triple(100, 100, 1), Triple(8, 300, 24), Triple(0, 4, 30))
        add(ParityCase("the camera that is not there", ask("synthetic") { put("sizes", strings(sizes.map { "${it.first} ${it.second} ${it.third}" })) }, buildJsonObject {
            put("frames", strings(sizes.flatMap { (w, h, fps) -> listOf(0, 1, 29, 30, 59, 60, 255, 256, -1).map { sha(SyntheticCamera.frame(it, fps, w, h)) } })); put("whole", sha(SyntheticCamera.frame(77))); put("still", answered { JsonPrimitive(sha(SyntheticCamera.frame(1, 0, 4, 4))) })
        }))
        fun planes(px: IntArray, w: Int, h: Int): String {
            val y = ByteArray(w * h); val u = ByteArray(Yuv420.chromaWidth(w) * Yuv420.chromaHeight(h)); val v = ByteArray(u.size)
            Yuv420.convert(px, w, h, y, u, v)
            return listOf(y, u, v).joinToString(" ", transform = ParityJson::hex)
        }
        val random = SplitMix(20_261_227)
        for ((w, h) in listOf(2 to 2, 1 to 1, 3 to 3, 4 to 2, 5 to 4, 0 to 0, 1 to 4)) {
            val px = IntArray(w * h) { random.next().toInt() }
            add(ParityCase("pixels for an encoder, $w by $h", ask("yuv") { put("width", w); put("height", h); put("argb", buildJsonArray { px.forEach { add(it.toLong() and 0xFFFFFFFF) } }) }, JsonPrimitive(planes(px, w, h))))
        }
        val plain = listOf(0xFF000000, 0xFFFFFFFF, 0xFFFF0000, 0xFF00FF00, 0xFF0000FF, 0x00FFFFFF, 0xFFFFFF00, 0xFF808080)
        add(ParityCase("plain colours for an encoder", ask("plain") { put("argb", buildJsonArray { plain.forEach { add(it) } }) }, strings(plain.map { c -> "${Yuv420.luma(c.toInt()).toInt() and 0xFF} " + planes(IntArray(4) { c.toInt() }, 2, 2) })))
        add(ParityCase("planes too small", ask("small"), buildJsonArray {
            for ((n, y, c) in listOf(Triple(3, 4, 1), Triple(4, 3, 1), Triple(4, 4, 0), Triple(4, 4, 1))) add(answered { Yuv420.convert(IntArray(n), 2, 2, ByteArray(y), ByteArray(c), ByteArray(c)); JsonPrimitive("made") })
            for ((u, v) in listOf(0 to 1, 1 to 0)) add(answered { Yuv420.convert(IntArray(4), 2, 2, ByteArray(4), ByteArray(u), ByteArray(v)); JsonPrimitive("made") })
        }))
        val sounds = listOf(Triple(48_000, 1, 0L), Triple(44_100, 2, 1_000_001L), Triple(16_000, 1, -5L), Triple(48_000, 2, 0x1_0000_0000L), Triple(-1, 40_000, 77L))
        add(ParityCase("sound headers", ask("headers") { put("sounds", strings(sounds.map { "${it.first} ${it.second} ${it.third}" })) }, strings(sounds.map { (r, c, n) -> ParityJson.hex(Wav.header(r, c, n)) })))
        fun chunk(id: String, body: ByteArray, size: Long = body.size.toLong()) = id.encodeToByteArray() + ByteArray(4) { (size shr (8 * it)).toByte() } + body
        val fmt = Wav.header(48_000, 2, 0).copyOfRange(20, 36)
        val riff = "RIFF....WAVE".encodeToByteArray()
        fun with(at: Int, v: Int) = fmt.copyOf().also { it[at] = v.toByte() }
        val heads = listOf(
            "plain" to Wav.header(48_000, 2, 400), "cut short" to Wav.header(48_000, 1, 0), "says too much" to Wav.header(16_000, 1, 9_999), "too short to say" to Wav.header(48_000, 1, 0).copyOf(43), "no RIFF" to ByteArray(44), "no WAVE" to "RIFF....WAVX".encodeToByteArray() + ByteArray(40),
            "a chunk between" to riff + chunk("fmt ", fmt) + chunk("LIST", ByteArray(6)) + chunk("data", ByteArray(8)), "an odd chunk between" to riff + chunk("LIST", ByteArray(5)) + ByteArray(1) + chunk("fmt ", fmt) + chunk("data", ByteArray(8)), "no data" to riff + chunk("fmt ", fmt) + chunk("LIST", ByteArray(30)),
            "data before its shape" to riff + chunk("data", ByteArray(8)) + chunk("fmt ", fmt), "not PCM" to riff + chunk("fmt ", with(0, 3)) + chunk("data", ByteArray(8)), "eight bits" to riff + chunk("fmt ", with(14, 8)) + chunk("data", ByteArray(8)), "no rate" to riff + chunk("fmt ", fmt.copyOf().also { it.fill(0, 4, 8) }) + chunk("data", ByteArray(8)), "no channels" to riff + chunk("fmt ", with(2, 0)) + chunk("data", ByteArray(8)),
            "a rate past an Int" to riff + chunk("fmt ", with(7, 0x80)) + chunk("data", ByteArray(8)), "a shape cut off" to riff + chunk("LIST", ByteArray(12)) + chunk("fmt ", fmt.copyOf(12)), "a chunk of four thousand million" to riff + chunk("LIST", ByteArray(30), 0xFFFF_FFFFL), "a chunk past an Int's end" to riff + chunk("LIST", ByteArray(30), 0x7FFF_FFFFL),
            "a chunk said to be less than nothing" to riff + chunk("LIST", ByteArray(0), 0xFFFF_FFF0L) + chunk("fmt ", fmt) + chunk("data", ByteArray(8)),
            "a chunk just within one" to riff + chunk("LIST", ByteArray(30), 0x7FFF_FF00L), "three channels, a byte over" to riff + chunk("fmt ", with(2, 3)) + chunk("data", ByteArray(13)), "too many channels" to riff + chunk("fmt ", with(3, 0xFF)) + chunk("data", ByteArray(8)),
        )
        for ((name, head) in heads) add(ParityCase("a sound's header, $name", ask("read") { put("head", ParityJson.hex(head)) }, buildJsonArray {
            for (length in listOf(head.size.toLong(), 1_000_044L, 0L, 451L)) add(answered { Wav.read(head, length)?.let { JsonPrimitive("${it.rate} ${it.channels} ${it.dataStart} ${it.dataBytes} ${it.frames} ${it.durationMs}") } ?: JsonNull })
        }))
        add(ParityCase("a sound of no rate", ask("noRate"), strings(listOf(Wav.Info(0, 1, 44, 100), Wav.Info(10, 0, 44, 100)).map { "${it.frames} ${it.durationMs}" })))
        fun every(ms: Long, n: Int, from: Long = 0) = List(n) { from + it * ms }
        val kept = listOf(emptyList<Long>() to 1000L, listOf(5L) to 100L, every(100, 21) to 2100L, every(900, 2) to 1800L, every(1000, 3) to 2500L, every(1001, 3) to 2500L, every(900, 5) to 5030L, every(400, 5) to 5300L, every(10, 3) to 0L, every(10, 3) to -5L, listOf(0L, 5L, 3L) to 100L, every(999, 9) to 9_040L)
        for ((i, k) in kept.withIndex()) add(ParityCase("a take judged, ${i + 1}", ask("judge") { put("stamps", buildJsonArray { k.first.forEach { add(it) } }); put("ms", k.second) }, buildJsonObject {
            put("said", strings(listOf(0.0, 7.849999, 28.0).map { TakeRate.judge(k.first, k.second, it).let { v -> "${v.ok} ${v.words}" } })); put("rate", ParityJson.double(TakeRate.rate(k.first.size, k.second))); put("gap", TakeRate.longestGap(k.first))
        }))
        val numbers = listOf(0.0, 0.04, 0.05, 0.95, 0.949, 0.995, 2.96, 3.0, 12.345, -0.26, 1e18, Double.NaN)
        add(ParityCase("a rate said", ask("said") { put("numbers", buildJsonArray { numbers.forEach { add(ParityJson.double(it)) } }) }, strings(numbers.flatMap { v -> listOf(1, 2, 3).map { TakeRate.said(v, it) } })))
    }
}
