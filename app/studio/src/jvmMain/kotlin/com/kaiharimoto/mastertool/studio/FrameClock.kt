package com.kaiharimoto.mastertool.studio

import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.graphics.asComposeCanvas
import kotlinx.coroutines.delay

private const val FRAME_NANOS = 16_666_667L

/**
 * A frame clock that advances in real time and in stage time at once.
 *
 * Animations integrate the nanos they are handed; the network hands back card
 * art on other threads and needs the wall clock to move for its callbacks to
 * land. Advancing only one of the two is how a harness photographs either a
 * frozen screen or a screen with no pictures on it.
 */
internal class FrameClock(private val scene: ImageComposeScene, private val pauseMillis: Long) {
    private var nanos = 0L

    suspend fun run(frames: Int) {
        repeat(frames) {
            scene.render(nanos)
            nanos += FRAME_NANOS
            if (pauseMillis > 0) delay(pauseMillis)
        }
    }

    fun frame() = scene.render(nanos)

    /** One frame, and how long it took to raster. No pause: this is a stopwatch. */
    fun timed(): Long {
        val started = System.nanoTime()
        scene.render(nanos)
        val took = System.nanoTime() - started
        nanos += FRAME_NANOS
        return took
    }

    /**
     * One frame with Compose's own work only — recomposition, layout and recording the layers — drawn into a picture
     * recorder rather than rastered, and how long it took (PerfStudio: software raster hides everything else). The layers
     * a recording canvas is handed are kept as references, not drawn.
     */
    fun composeOnly(): Long {
        val inner = composeScene ?: return timed()
        val recorder = org.jetbrains.skia.PictureRecorder()
        val canvas = recorder.beginRecording(org.jetbrains.skia.Rect.makeWH(4096f, 4096f))
        val started = System.nanoTime()
        renderInto.invoke(inner, canvas.asComposeCanvas(), nanos)
        val took = System.nanoTime() - started
        recorder.finishRecordingAsPicture().close()
        recorder.close()
        nanos += FRAME_NANOS
        return took
    }

    private val composeScene: Any? = runCatching {
        ImageComposeScene::class.java.getDeclaredField("scene").apply { isAccessible = true }.get(scene)
    }.getOrNull()

    private val renderInto by lazy {
        composeScene!!.javaClass.methods.first { it.name == "render" && it.parameterCount == 2 }
    }
}
