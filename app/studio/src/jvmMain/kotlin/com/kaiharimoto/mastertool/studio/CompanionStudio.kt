package com.kaiharimoto.mastertool.studio

import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.InternalComposeUiApi
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.input.pointer.PointerButton
import androidx.compose.ui.input.pointer.PointerButtons
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.PointerType
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.text.AnnotatedString
import com.kaiharimoto.neue.NeueHolders
import java.io.File

/**
 * `--companion=<script>`: the Duel Companion opened over the made-up scene and worked by its words, for the Rust rewrite's
 * companion (`docs/rust/R5.md`, `fixtures/ui/companion/`). The script is a file, a step a line:
 *
 * - `press <words>`: a finger pressed and let go in the middle of what says those words, by its text or its description;
 *   `press <words> #2` the second of them on the page, in the tree's order.
 * - `type <words>`: the page's text field set to those words, as typing them would.
 * - `shot <name>`: `<name>.png` and `<name>.semantics.jsonl` in `--out`.
 *
 * The match is the studio's own data folder's (`XDG_DATA_HOME`), so a run starts from an empty one. The round timer is
 * never started: a running clock would draw another second each time.
 */
internal object CompanionStudio {

    suspend fun run(script: File, scene: ImageComposeScene, clock: FrameClock, h: NeueHolders, out: File) {
        h.neue.openCompanion()
        clock.run(60)
        script.readLines().map { it.trim() }.filter { it.isNotEmpty() && !it.startsWith("//") }.forEach { line ->
            val (kind, words) = line.split(" ", limit = 2).let { it[0] to it.getOrElse(1) { "" } }
            when (kind) {
                "press" -> press(scene, clock, words)
                "type" -> {
                    val field = nodes(scene).last { it.config.contains(SemanticsActions.SetText) }
                    field.config[SemanticsActions.SetText].action?.invoke(AnnotatedString(words))
                    clock.run(60)
                }
                "shot" -> SemanticsDump.saveShot(clock.frame(), scene, File(out, "$words.png"), "companion", File(out, "$words.semantics.jsonl").path)
                else -> error("--companion: no step $kind")
            }
        }
    }

    @OptIn(ExperimentalComposeUiApi::class, InternalComposeUiApi::class)
    private fun nodes(scene: ImageComposeScene): List<SemanticsNode> = buildList {
        fun visit(node: SemanticsNode) {
            add(node)
            node.children.forEach(::visit)
        }
        scene.semanticsOwners.forEach { visit(it.unmergedRootSemanticsNode) }
    }

    /** Where what says [words] stands, its [nth] on the page; the largest box that says them, so a control and not its word. */
    private fun box(scene: ImageComposeScene, words: String, nth: Int): Rect {
        val said = nodes(scene).filter { node ->
            node.config.getOrNull(SemanticsProperties.ContentDescription)?.any { it == words } == true ||
                node.config.getOrNull(SemanticsProperties.Text)?.any { it.text == words } == true
        }.map { it.boundsInRoot }.filter { it.width > 0 && it.height > 0 }
        // A control says its words and holds a text that says them too: the text inside is the same place.
        val places = said.filterIndexed { i, r -> said.take(i).none { it.contains(r.center) } }
        return places.getOrNull(nth - 1) ?: error("--companion: \"$words\" #$nth is not on the page: ${places.size} of it")
    }

    private suspend fun press(scene: ImageComposeScene, clock: FrameClock, words: String) {
        val nth = Regex(" #([0-9]+)$").find(words)
        val at: Offset = box(scene, if (nth == null) words else words.removeSuffix(nth.value), nth?.groupValues?.get(1)?.toInt() ?: 1).center
        scene.sendPointerEvent(PointerEventType.Press, at, type = PointerType.Touch, buttons = PointerButtons(isPrimaryPressed = true), button = PointerButton.Primary)
        clock.run(3)
        scene.sendPointerEvent(PointerEventType.Release, at, type = PointerType.Touch, buttons = PointerButtons(), button = PointerButton.Primary)
        clock.run(60)
        println("[neue-studio] companion pressed \"$words\" at ${at.x}, ${at.y}")
    }
}
