package com.kaiharimoto.mastertool.studio

import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.InternalComposeUiApi
import androidx.compose.ui.semantics.SemanticsNode
import org.jetbrains.skia.EncodedImageFormat
import org.jetbrains.skia.Image
import java.io.File

/**
 * `--semantics=<file>`: the scene's semantics tree as it stands when the shot is taken, every node with its bounds in
 * the page's pixels and every property by its own name (text, description, role, the cursor's label and the rest).
 * The Rust rewrite holds its pages to it (`docs/rust/R3.md`): where each card and each word of chrome stands, and the
 * names and roles AccessKit will owe, read from the real app with nothing added to it.
 *
 * One JSON object a line, parents before their children, so a reader can rebuild the tree and a diff reads as lines.
 */
internal object SemanticsDump {
    /**
     * The shot as a PNG at [file], said with its [size], and with `--semantics=<file>` ([semantics]) the tree beside it.
     * Out of `neueMain`, whose lambda is at the JVM's limit for one method's size.
     */
    fun saveShot(frame: Image, scene: ImageComposeScene, file: File, size: String, semantics: String?) {
        val png = frame.encodeToData(EncodedImageFormat.PNG) ?: error("Skia declined to encode ${file.name}")
        file.writeBytes(png.bytes)
        println("[neue-studio] ${file.name}  ${png.size / 1024} KiB  $size")
        semantics?.let { write(scene, File(it)) }
    }

    @OptIn(ExperimentalComposeUiApi::class, InternalComposeUiApi::class)
    fun write(scene: ImageComposeScene, file: File) {
        val lines = StringBuilder()
        var owners = 0
        for (owner in scene.semanticsOwners) {
            fun visit(node: SemanticsNode, parent: Int?) {
                val r = node.boundsInRoot
                lines.append("{\"id\":").append(node.id)
                    .append(",\"parent\":").append(parent?.toString() ?: "null")
                    .append(",\"owner\":").append(owners)
                    .append(",\"bounds\":[").append(listOf(r.left, r.top, r.right, r.bottom).joinToString(",") { it.toString() }).append(']')
                    .append(",\"props\":{")
                lines.append(node.config.map { (key, value) -> quote(key.name) + ":" + quote(value.toString()) }.sorted().joinToString(","))
                lines.append("}}\n")
                node.children.forEach { visit(it, node.id) }
            }
            visit(owner.unmergedRootSemanticsNode, null)
            owners++
        }
        file.parentFile?.mkdirs()
        file.writeText(lines.toString())
        println("[neue-studio] semantics: ${lines.count { it == '\n' }} nodes in $owners trees to ${file.path}")
    }

    /** A JSON string, every character past ASCII written as `\uXXXX`, so the file is plain ASCII as the fixtures are. */
    private fun quote(text: String): String = buildString {
        append('"')
        for (c in text) {
            when {
                c == '"' -> append("\\\"")
                c == '\\' -> append("\\\\")
                c.code < 0x20 || c.code > 0x7e -> append("\\u").append(c.code.toString(16).padStart(4, '0'))
                else -> append(c)
            }
        }
        append('"')
    }
}
