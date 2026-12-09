package com.kaiharimoto.neue.ai

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameMillis
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.AiDemo
import com.kaiharimoto.mastertool.core.ai.text.ChatMarkdown
import com.kaiharimoto.neue.ai.avatar.AiName
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuGrid

/**
 * "What can you do?" (1.0.46, kai: "teach the user the capabilities of Ai with an animated
 * demo"): a scripted conversation per capability (`AiDemo`, core), played in the panel as
 * the real thing plays — the person's line, what Ai did as it did it, then its answer
 * written out, tables and charts and card art included. No model is called, so it costs
 * nothing and says the same thing every time. Only words appear; nothing moves.
 */
@Composable
internal fun AiDemoView(ai: AiState, modifier: Modifier = Modifier) {
    val c = Nu.colors
    val scenes = AiDemo.scenes
    var at by remember { mutableIntStateOf(ai.demoStill ?: 0) }
    val scene = scenes[at.coerceIn(0, scenes.lastIndex)]
    // Where the scene is: 0 the person's line; then one step per activity line; then the reply, a letter at a time.
    val still = ai.demoStill != null
    var lines by remember(at) { mutableIntStateOf(if (still) scene.activity.size else 0) }
    var shown by remember(at) { mutableIntStateOf(if (still) scene.reply.length else 0) }
    val reply = scene.reply
    LaunchedEffect(at) {
        if (still) return@LaunchedEffect
        kotlinx.coroutines.delay(500)
        // not ambient: the demo's few activity lines, one each 420 ms, once, when What can you do? is shown
        repeat(scene.activity.size) {
            kotlinx.coroutines.delay(420)
            lines = it + 1
        }
        kotlinx.coroutines.delay(300)
        var start = -1L
        // not ambient: the demo's reply typed once to its end, about 260 letters a second
        while (shown < reply.length) {
            withFrameMillis { now ->
                if (start < 0) start = now
                // About 260 letters a second: quick enough to read along, slow enough to see it write.
                shown = ((now - start) * 0.26).toInt().coerceAtMost(reply.length)
            }
        }
    }
    val done = shown >= reply.length
    val scroll = rememberScrollState()
    LaunchedEffect(shown / 120, lines) { scroll.scrollTo(scroll.maxValue) }
    Column(modifier) {
        Column(
            Modifier.weight(1f).fillMaxWidth().verticalScroll(scroll).padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            // Where it is, in words (no dots along the foot): `3 of 8`.
            Row(verticalAlignment = Alignment.CenterVertically) {
                Label("${at + 1} of ${scenes.size}", Modifier.weight(1f), quiet = true)
                Action("Skip", { ai.demoOpen = false })
            }
            Title(scene.title, maxLines = 2)
            Words(scene.caption)
            // The person's line as the conversation sets it (board `06-ai`): `You` over the words, no grey box.
            Column(Modifier.fillMaxWidth().padding(top = 4.dp), verticalArrangement = Arrangement.spacedBy(NuGrid.unit)) {
                Label("You")
                Words(scene.person)
            }
            scene.activity.take(lines).forEach { line -> ActivityLine(line, isError = false) }
            if (shown > 0) {
                val text = reply.take(shown)
                val blocks = remember(text, done) { ChatMarkdown.parse(text, streaming = !done) }
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    AiName(ai.name, c.quiet)
                    blocks.forEach { MarkdownBlock(ai, it) }
                }
            }
        }
        // The way on, at the foot: the one to press last, in Medium.
        Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp), verticalAlignment = Alignment.CenterVertically) {
            if (at > 0) Action("Back", { at -= 1 }, Modifier.flushStart())
            Box(Modifier.weight(1f))
            if (at < scenes.lastIndex) {
                Action("Next", { at += 1 }, primary = done, goes = true)
            } else {
                Action("Start chatting", { ai.demoOpen = false; ai.focusTick++ }, primary = true, goes = true)
            }
        }
    }
}
