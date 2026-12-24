package com.kaiharimoto.neue.world.system

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.swing.Swing

/** The Terminal keeps to its last line: as it opens, as it grows, and once it holds its most lines (B670). */
class FollowEndTest {
    @Test
    fun itOpensAtItsEndAndGoesOnWhenItGrowsNoMore() = runBlocking(Dispatchers.Swing) {
        val list = LazyListState()
        var size by mutableStateOf(100)
        var printed by mutableStateOf(100L)
        val scene = ImageComposeScene(200, 200, Density(1f), coroutineContext = coroutineContext) {
            FollowEnd(list, "a world", size, printed)
            LazyColumn(Modifier.fillMaxSize(), state = list) { items(size) { Box(Modifier.height((20 + printed % 7).toInt().dp)) } }
        }
        var at = 0L
        suspend fun settle() = repeat(12) {
            at += 16_000_000
            scene.render(at)
            delay(2)
        }
        try {
            settle()
            assertFalse(list.canScrollForward, "it opens at its last line")
            size = 140
            printed = 140
            settle()
            assertFalse(list.canScrollForward, "it grew")
            // The most lines it holds: new ones come as old ones go.
            list.scrollToItem(0)
            settle()
            assertTrue(list.canScrollForward)
            printed = 141
            settle()
            assertFalse(list.canScrollForward, "a line came and its size is as it was")
        } finally {
            scene.close()
        }
    }
}
