package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.present.Element
import com.kaiharimoto.mastertool.core.present.Para
import com.kaiharimoto.mastertool.core.present.PresentCodec
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.Slide
import com.kaiharimoto.mastertool.core.present.record.SyntheticCamera
import com.kaiharimoto.mastertool.core.present.record.Take
import com.kaiharimoto.mastertool.core.present.record.TakeCodec
import com.kaiharimoto.mastertool.core.present.record.TakeEvent
import com.kaiharimoto.mastertool.core.present.record.WavWriter
import com.kaiharimoto.mastertool.core.present.stage.WebcamZone
import com.kaiharimoto.neue.platform.RenderRequest
import com.kaiharimoto.neue.platform.RenderResult
import com.kaiharimoto.neue.present.paint.SlideContext
import com.kaiharimoto.neue.present.paint.SlideFontSet
import com.kaiharimoto.neue.present.record.Bgra
import com.kaiharimoto.neue.present.record.CameraWriter
import com.kaiharimoto.neue.present.record.TakeRenderer
import kotlinx.coroutines.runBlocking
import org.bytedeco.javacv.FFmpegFrameGrabber
import java.io.File
import kotlin.math.sin
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue
import kotlin.test.fail

/**
 * A take both apps can make a video of (the Rust rewrite, `fixtures/takes/`): `kotlin/` is recorded here and rendered by Rust's
 * tests, `rust/` is recorded there and rendered here. Everything in them is made up. `NEUE_TAKES_WRITE=1` records `kotlin/`
 * again.
 */
class TakeFixtureTest {
    private val takes = File("../../fixtures/takes")

    /** FFmpeg's natives load here, or the test says so and stops. */
    private fun ffmpegHere(): Boolean = runCatching { org.bytedeco.javacpp.Loader.load(org.bytedeco.ffmpeg.global.avcodec::class.java) }
        .onFailure { println("[take-fixture] FFmpeg's natives do not load here (${it.message}); skipped") }.isSuccess

    private fun render(folder: File, scratch: File): Pair<Take, Int> {
        // Beside a copy: a render writes into the take's own folder.
        scratch.deleteRecursively()
        folder.copyRecursively(scratch)
        val take = assertNotNull(TakeCodec.decode(File(scratch, Take.FILE).readText()))
        val p = assertNotNull(PresentCodec.decode(File(scratch, Take.PRESENTATION).readText()))
        val ctx = SlideContext(p, SlideFontSet(emptyMap()), { null }, { null })
        val result = runBlocking { TakeRenderer.render(RenderRequest(take, scratch, p, width = 320, height = 180), ctx, null, {}) }
        val done = result as? RenderResult.Done ?: fail("the render failed: $result")
        val grabber = FFmpegFrameGrabber(done.file)
        grabber.start()
        var pictures = 0
        while (grabber.grabImage() != null) pictures++
        assertTrue(take.audio == null || grabber.audioChannels > 0, "it has its sound")
        grabber.stop()
        grabber.release()
        return take to pictures
    }

    @Test
    fun aTakeRecordedByRustRendersHere() {
        if (!ffmpegHere()) return
        val (take, pictures) = render(File(takes, "rust"), File("build/take-fixture"))
        assertEquals("Take 1", take.name)
        assertEquals((take.durationMs * take.fps / 1000).toInt(), pictures)
    }

    @Test
    fun aTakeOfOursIsRecordedForRust() {
        if (!ffmpegHere()) return
        val folder = File(takes, "kotlin")
        if (System.getenv("NEUE_TAKES_WRITE") != null) write(folder)
        val (take, pictures) = render(folder, File("build/take-fixture-own"))
        assertEquals(Take.CAMERA, take.camera)
        assertEquals(30, pictures)
    }

    /** A second of a made-up talk: the synthetic camera from its 200th millisecond, a tone, and a move halfway. */
    private fun write(folder: File) {
        folder.deleteRecursively()
        folder.mkdirs()
        fun slide(id: String) = Slide(id, title = "Slide $id", elements = listOf(
            Element("t$id", Element.TEXT, 0.05f, 0.1f, 0.9f, 0.3f, anchor = Element.ANCHOR_STAGE, paras = listOf(Para.of("Made-up $id"))),
        ))
        val p = Presentation(
            "p-takes", "A made-up talk", webcam = WebcamZone(enabled = true, preset = WebcamZone.BOTTOM_RIGHT), slides = listOf(slide("one"), slide("two")),
        )
        File(folder, Take.PRESENTATION).writeText(PresentCodec.encode(p))
        val camera = CameraWriter(File(folder, Take.CAMERA), 160, 90)
        camera.start()
        for (n in 6 until 30) camera.write(Bgra(160, 90, 160 * 4, SyntheticCamera.bgra(SyntheticCamera.frame(n, 30, 160, 90))), n * 1000L / 30)
        camera.close()
        WavWriter(File(folder, Take.AUDIO), 8_000, 1).apply {
            // Sixteen bits a sample, the low byte first.
            val samples = ByteArray(16_000) { i -> ((sin(i / 2 * 0.35) * 9_000).toInt() shr (8 * (i % 2))).toByte() }
            write(samples, samples.size)
            close()
        }
        val events = listOf(TakeEvent(0, TakeEvent.GO), TakeEvent(500, TakeEvent.GO, slide = 1))
        val take = Take("t-kotlin", p.id, "Take 1", startedAt = 1_797_300_000_000, durationMs = 1_000, events = events, camera = Take.CAMERA, audio = Take.AUDIO, fps = 30)
        File(folder, Take.FILE).writeText(TakeCodec.encode(take))
    }
}
