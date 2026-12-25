package com.kaiharimoto.neue.ai

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.width
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.Test
import kotlin.test.assertEquals

/** Send is whole on the narrowest phone, beside everything that stands on its line (B1032). */
@OptIn(ExperimentalTestApi::class)
class ComposerRoomTest {
    private fun wide(words: List<String>, between: Int, width: Int): Float {
        var last = 0f
        runComposeUiTest {
            setContent {
                NuTheme(NuLook.LIGHT) {
                    Box(Modifier.width(width.dp)) {
                        Row(horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * between)) {
                            words.dropLast(1).forEach { Action(it, {}, opens = it == "Photo") }
                            Box(Modifier.weight(1f)) {}
                            Box(Modifier.testTag("last")) { Action(words.last(), {}, primary = true) }
                        }
                    }
                }
            }
            last = onNodeWithTag("last").getUnclippedBoundsInRoot().let { (it.right - it.left).value }
        }
        return last
    }

    @Test
    fun theWordThatSendsIsNeverCutOnAPhone() {
        val phone = 360 - 32
        for ((queues, listens) in listOf(false to false, true to false, false to true)) {
            val room = ComposerRoom.of(phone.toFloat(), camera = true, queues, listens)
            val words = listOf("Picture", "Speak", if (listens) "End talk" else "Talk") + listOfNotNull("Photo".takeIf { room.photo }) +
                (if (queues) listOf("Queue", "Stop") else listOf("Send"))
            assertEquals(wide(words, room.between, 2_000), wide(words, room.between, phone), 0.5f, "$words")
        }
        assertEquals(ComposerRoom(3, true), ComposerRoom.of(400f, camera = true, queues = true, listens = true))
        assertEquals(ComposerRoom(3, false), ComposerRoom.of(312f, camera = false, queues = false, listens = false))
    }
}
