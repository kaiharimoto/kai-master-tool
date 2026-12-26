package com.kaiharimoto.neue.perf

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Density
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.swing.Swing
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * The studio's rest measure has no edge of its own (`docs/PERFORMANCE.md` §1): an empty scene, settled and then watched as
 * `--measure` watches a page at rest, asks for no frame. A frame the studio counts at rest is the app's.
 */
class RestMeasureEdgeTest {
    @Test
    fun anEmptySceneAtRest() = runBlocking(Dispatchers.Swing) {
        val scene = ImageComposeScene(640, 480, Density(1f), coroutineContext = coroutineContext) { Box(Modifier.fillMaxSize().background(Color.White)) }
        var nanos = 0L
        repeat(30) { scene.render(nanos); nanos += 16_666_667L }
        val log = ArrayList<String>()
        val started = System.nanoTime()
        var frames = 0
        while (System.nanoTime() - started < 6_000_000_000L) {
            if (scene.hasInvalidations()) {
                log += "frame at ${(System.nanoTime() - started) / 1_000_000} ms"
                scene.render(nanos); nanos += 16_666_667L
                frames++
            } else delay(2)
        }
        println("REST EDGE: $frames frames in 6 s: $log")
        assertEquals(0, frames, "an empty scene asked for frames at rest: $log")
        scene.close()
    }
}
