package com.kaiharimoto.mastertool.studio

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.text.ExperimentalTextApi
import androidx.compose.ui.text.FontRasterizationSettings
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import com.kaiharimoto.neue.kit.NuText
import com.kaiharimoto.neue.kit.hold
import com.kaiharimoto.neue.theme.LocalNu
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuColors
import com.kaiharimoto.neue.theme.NuFonts
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import com.kaiharimoto.neue.theme.NuType
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.swing.Swing
import org.jetbrains.skia.Bitmap
import org.jetbrains.skia.ColorAlphaType
import org.jetbrains.skia.ColorType
import org.jetbrains.skia.EncodedImageFormat
import org.jetbrains.skia.ImageInfo
import java.io.File
import java.security.MessageDigest

/*
 * `tools/shoot.sh --specimen=r0 --out=<folder>` (the Rust rewrite, R0; docs/rust/R0.md): the picture a Rust toolkit's
 * render is compared with before one is chosen. Eight lines of Instrument Sans and four swatches on 640 x 360 dp, in the
 * three looks, each standard and at High contrast, at density 1 and 2: twelve pictures.
 *
 * Beside each picture goes a sidecar of what Kotlin answered: the tokens the look gave, the type styles, where each line
 * was placed and what its layout measured, the colour each swatch came out as. The sidecar is also the specimen's
 * description: a trial draws from it, so there is one account of what the specimen is, and it is this file's.
 *
 * It draws the kit's own `NuText` under the app's own `NuTheme`, with no pool, no state, no network and nothing that
 * moves. Text rasterization is the host's default (Slight hinting on Linux, Normal on Windows and macOS), so a
 * reference is drawn on Linux, where CI's studio job runs, and says so in its sidecar.
 *
 * The same run draws three pictures that are wrong on purpose, into `controls/<fault>/` ([Fault]): what a comparison
 * has to notice before its "the same" means anything.
 */

/** The only specimen there is. Another id is refused, so a typo never draws something that looks like a reference. */
private const val SPECIMEN = "r0"

private const val WIDTH = 640
private const val HEIGHT = 360
private const val TEXT_X = 24
private const val SWATCH_Y = 264
private const val SWATCH = 48

/** The four styles chrome has (`NuType`), by the name the sidecar gives each. */
private enum class Face(val word: String, val font: String, val of: (NuFonts) -> TextStyle) {
    LABEL("label", MEDIUM, { NuType.label(it) }),
    TEXT("text", REGULAR, { NuType.text(it) }),
    TEXT_MEDIUM("textMedium", MEDIUM, { NuType.textMedium(it) }),
    TITLE("title", REGULAR, { NuType.title(it) }),
}

/** A colour of the look, by the name the sidecar gives it. */
private enum class Tone(val word: String, val of: (NuColors) -> Color) {
    PAPER("paper", { it.paper }),
    INK("ink", { it.ink }),
    QUIET("quiet", { it.quiet }),
    SELECTION("selection", { it.selection }),
    VEIL("veil", { it.veil }),
    CARET("caret", { it.caret }),
}

/**
 * One picture drawn wrong on purpose, each a mistake a toolkit can make without saying so. A comparison that passes
 * one of these compares nothing.
 */
private enum class Fault(val word: String, val what: String) {
    /** Regular where Medium belongs and Medium where Regular does: the family resolved, the weight did not. */
    WEIGHTS("weights", "each line is set in the other cut"),
    /** The app's own JetBrains Mono, so the control does not depend on which fonts the host has. */
    FALLBACK("fallback", "every line is set in a face that is not Instrument Sans"),
    /** Quiet one step of 255 more opaque: lines 4 and 6 and the second swatch move by one level. */
    TOKEN("token", "quiet is one step of 255 more opaque"),
}

private const val REGULAR = "guide_instrumentsans_regular.ttf"
private const val MEDIUM = "guide_instrumentsans_medium.ttf"

/** One line of text: its top-left corner in dp, never its baseline, so layout and rasterization are told apart. */
private class Line(val y: Int, val face: Face, val tone: Tone, val text: String)

/**
 * Every character here is in both cuts (checked with fontTools when the specimen was designed), so no line can fall
 * back to a font of the host's. Lines 2 and 3 carry the tabular digits, line 5 the title's tracking, line 8 the pairs
 * that kern and the ligatures.
 */
private val LINES = listOf(
    Line(24, Face.LABEL, Tone.INK, "01 Builder · Label 12/16"),
    Line(48, Face.TEXT, Tone.INK, "Hamburgefonstiv 0123456789"),
    Line(72, Face.TEXT_MEDIUM, Tone.INK, "Main 40 · Extra 15 · Side 15"),
    Line(96, Face.TEXT, Tone.QUIET, "Search 14,709 cards…"),
    Line(120, Face.TITLE, Tone.INK, "Labrynth — 8000 · 58%"),
    Line(168, Face.LABEL, Tone.QUIET, "Ctrl K · 51–65% · −2"),
    Line(192, Face.TEXT, Tone.INK, "Pokémon café → ×3 ‹ ›"),
    Line(216, Face.TEXT, Tone.INK, "AVATAR To Wa fi fl ffi www ->"),
)

/** A square of [layers], the first drawn first: colour compositing with no text in it. */
private class Swatch(val x: Int, val name: String, val layers: List<Tone>)

private val SWATCHES = listOf(
    Swatch(24, "ink", listOf(Tone.INK)),
    Swatch(96, "quiet over paper", listOf(Tone.PAPER, Tone.QUIET)),
    Swatch(168, "selection over paper", listOf(Tone.PAPER, Tone.SELECTION)),
    Swatch(240, "veil over ink", listOf(Tone.INK, Tone.VEIL)),
)

/** What one picture's composition reported: where each line landed and what its layout measured. */
private class Report {
    val placed = arrayOfNulls<Pair<Offset, IntSize>>(LINES.size)
    val measured = arrayOfNulls<TextLayoutResult>(LINES.size)
    var styles: Map<Face, TextStyle> = emptyMap()
    var colors: NuColors? = null
}

@Composable
private fun SpecimenPage(report: Report, widthPx: Int, heightPx: Int, fault: Fault?) {
    val fonts = LocalNuFonts.current
    val nu = Nu.colors
    val measurer = rememberTextMeasurer(cacheSize = 0)
    val styles = remember(fonts, fault) {
        Face.entries.associateWith { face ->
            val style = face.of(fonts)
            when (fault) {
                Fault.WEIGHTS -> style.copy(fontWeight = if (style.fontWeight == FontWeight.Medium) FontWeight.Normal else FontWeight.Medium)
                Fault.FALLBACK -> style.copy(fontFamily = fonts.mono)
                else -> style
            }
        }
    }
    SideEffect { report.styles = styles; report.colors = nu }
    Box(Modifier.fillMaxSize().hold()) {
        for ((i, line) in LINES.withIndex()) {
            val style = styles.getValue(line.face)
            val color = line.tone.of(nu)
            NuText(
                line.text,
                Modifier.offset(TEXT_X.dp, line.y.dp).onGloballyPositioned { report.placed[i] = it.positionInRoot() to it.size },
                style = style,
                color = color,
            )
            // The same text, style and room as the line just drawn, measured again for its numbers: `specimenShot`
            // refuses a picture whose measured size is not the size the drawn line took.
            val layout = remember(line, style, color) {
                measurer.measure(line.text, style.copy(color = color), constraints = Constraints(maxWidth = widthPx, maxHeight = heightPx))
            }
            SideEffect { report.measured[i] = layout }
        }
        for (swatch in SWATCHES) {
            var square = Modifier.offset(swatch.x.dp, SWATCH_Y.dp).size(SWATCH.dp)
            for (layer in swatch.layers) square = square.background(layer.of(nu))
            Box(square)
        }
    }
}

/** `--specimen=r0`: all twelve pictures, their sidecars and a manifest, into [out]. */
fun specimenShot(map: Map<String, String>, out: File) {
    val id = map["specimen"]
    require(id == SPECIMEN) { "--specimen=$id: the only specimen is $SPECIMEN" }
    val fonts = listOf(REGULAR, MEDIUM).associateWith { name ->
        val path = "composeResources/com.kaiharimoto.table.res/font/$name"
        val bytes = Thread.currentThread().contextClassLoader.getResourceAsStream(path)?.use { it.readBytes() } ?: error("$path is not in this build")
        sha256(bytes)
    }
    val pictures = mutableListOf<String>()
    for (look in NuLook.entries) for (high in listOf(false, true)) for (density in listOf(1, 2)) {
        val name = "specimen-${look.name.lowercase()}${if (high) "-high" else ""}-${density}x"
        val (png, sidecar, pixels) = picture(name, look, high, density, fonts, fault = null)
        File(out, "$name.png").writeBytes(png)
        File(out, "$name.json").writeBytes(sidecar)
        pictures += """{"name":${quote(name)},"png":${quote(sha256(png))},"sidecar":${quote(sha256(sidecar))},"pixels":${quote(pixels)}}"""
        println("[neue-studio] specimen: ${File(out, "$name.png")}  ${WIDTH * density}x${HEIGHT * density} @${density}x")
    }
    // The controls: Light at density 1, once for each fault, under the name of the picture each stands in for.
    val controls = mutableListOf<String>()
    for (fault in Fault.entries) {
        val name = "specimen-light-1x"
        val folder = File(out, "controls/${fault.word}").apply { mkdirs() }
        val (png, sidecar, pixels) = picture(name, NuLook.LIGHT, high = false, density = 1, fonts, fault)
        File(folder, "$name.png").writeBytes(png)
        File(folder, "$name.json").writeBytes(sidecar)
        controls += """{"fault":${quote(fault.word)},"what":${quote(fault.what)},"name":${quote(name)},"png":${quote(sha256(png))},"sidecar":${quote(sha256(sidecar))},"pixels":${quote(pixels)}}"""
        println("[neue-studio] specimen: ${File(folder, "$name.png")}  wrong on purpose (${fault.what})")
    }
    val manifest = buildString {
        append("{\n")
        append("\"format\":1,\n")
        append("\"specimen\":${quote(SPECIMEN)},\n")
        append("\"generator\":\"tools/shoot.sh --specimen=$SPECIMEN (app/studio, SpecimenStudio.kt)\",\n")
        append("\"commit\":${quote(map["commit"] ?: "unknown")},\n")
        append("\"pictures\":[\n")
        append(pictures.joinToString(",\n"))
        append("\n],\n")
        append("\"controls\":[\n")
        append(controls.joinToString(",\n"))
        append("\n]\n}\n")
    }
    File(out, "manifest.json").writeBytes(manifest.toByteArray(Charsets.US_ASCII))
    println("[neue-studio] specimen: ${pictures.size} pictures, ${controls.size} controls and a manifest in $out")
}

private fun picture(name: String, look: NuLook, high: Boolean, density: Int, fonts: Map<String, String>, fault: Fault?): Triple<ByteArray, ByteArray, String> {
    val width = WIDTH * density
    val height = HEIGHT * density
    val report = Report()
    var png = ByteArray(0)
    var rgba = ByteArray(0)
    runBlocking(Dispatchers.Swing) {
        val scene = ImageComposeScene(width, height, Density(density.toFloat()), coroutineContext = coroutineContext) {
            NuTheme(look, high) {
                if (fault == Fault.TOKEN) {
                    val nu = Nu.colors
                    CompositionLocalProvider(LocalNu provides nu.copy(quiet = nu.quiet.copy(alpha = nu.quiet.alpha + 1f / 255f))) {
                        SpecimenPage(report, width, height, fault)
                    }
                } else {
                    SpecimenPage(report, width, height, fault)
                }
            }
        }
        try {
            var nanos = 0L
            repeat(30) { scene.render(nanos); nanos += 16_666_667L }
            val image = scene.render(nanos)
            png = image.encodeToData(EncodedImageFormat.PNG)?.bytes ?: error("$name: no encode")
            rgba = Bitmap.makeFromImage(image).readPixels(ImageInfo(width, height, ColorType.RGBA_8888, ColorAlphaType.UNPREMUL), width * 4, 0, 0)
                ?: error("$name: no pixels")
        } finally {
            scene.close()
        }
    }
    check(rgba.size == width * height * 4) { "$name: ${rgba.size} bytes of pixels for $width x $height" }
    check((3 until rgba.size step 4).all { rgba[it] == 0xFF.toByte() }) { "$name: the picture is not opaque" }
    val colors = report.colors ?: error("$name: the page was never composed")

    fun rgb(x: Int, y: Int): Int {
        val at = (y * width + x) * 4
        return ((rgba[at].toInt() and 255) shl 16) or ((rgba[at + 1].toInt() and 255) shl 8) or (rgba[at + 2].toInt() and 255)
    }

    /** The one colour of a rectangle given in dp, or a failure: a swatch and the page's own corner are flat. */
    fun flat(what: String, x: Int, y: Int, w: Int, h: Int): Int {
        val first = rgb(x * density, y * density)
        for (py in y * density until (y + h) * density) for (px in x * density until (x + w) * density) {
            check(rgb(px, py) == first) { "$name: $what is not one colour at $px,$py" }
        }
        return first
    }

    val json = StringBuilder()
    json.append("{\n")
    json.append("\"format\":1,\n")
    json.append("\"specimen\":${quote(SPECIMEN)},\n")
    json.append("\"name\":${quote(name)},\n")
    if (fault != null) json.append("\"fault\":${quote(fault.word)},\n")
    json.append("\"look\":${quote(look.name.lowercase())},\n")
    json.append("\"high\":$high,\n")
    json.append("\"density\":$density,\n")
    json.append("\"canvas\":{\"width\":$width,\"height\":$height,\"widthDp\":$WIDTH,\"heightDp\":$HEIGHT},\n")
    json.append("\"tokens\":{")
    json.append(Tone.entries.joinToString(",") { "${quote(it.word)}:${quote(argb(it.of(colors)))}" })
    json.append("},\n")
    json.append("\"styles\":{\n")
    json.append(Face.entries.joinToString(",\n") { face ->
        val style = report.styles[face] ?: error("$name: no style for ${face.word}")
        check(style.fontSize.isSp && style.lineHeight.isSp) { "$name: ${face.word} is not set in sp" }
        val tracking = style.letterSpacing
        check(tracking.isEm || tracking.value == 0f) { "$name: ${face.word}'s tracking is neither em nor nothing" }
        // In thousandths of an em, as fixtures/ui/tokens.json writes it: a whole number, the same in both files.
        val thousandths = if (tracking.isEm) Math.round(tracking.value * 1000f) else 0
        "${quote(face.word)}:{\"font\":${quote(face.font)},\"weight\":${style.fontWeight?.weight ?: error("no weight")}," +
            "\"size\":${number(style.fontSize.value)},\"lineHeight\":${number(style.lineHeight.value)}," +
            "\"letterSpacingThousandthsOfEm\":$thousandths}"
    })
    json.append("\n},\n")
    json.append("\"lines\":[\n")
    json.append(LINES.withIndex().joinToString(",\n") { (i, line) ->
        val (at, size) = report.placed[i] ?: error("$name: line ${i + 1} was never placed")
        val layout = report.measured[i] ?: error("$name: line ${i + 1} was never measured")
        check(layout.size == size) { "$name: line ${i + 1} measured ${layout.size} and was drawn at $size" }
        check(layout.lineCount == 1) { "$name: line ${i + 1} wrapped to ${layout.lineCount} lines" }
        check(at.x == (TEXT_X * density).toFloat() && at.y == (line.y * density).toFloat()) { "$name: line ${i + 1} landed at $at" }
        "{\"text\":${quote(line.text)},\"style\":${quote(line.face.word)},\"colour\":${quote(line.tone.word)}," +
            "\"x\":$TEXT_X,\"y\":${line.y}," +
            "\"box\":{\"width\":${size.width},\"height\":${size.height}}," +
            "\"measured\":{\"width\":${number(layout.getLineRight(0) - layout.getLineLeft(0))}," +
            "\"left\":${number(layout.getLineLeft(0))}," +
            "\"top\":${number(layout.getLineTop(0))},\"baseline\":${number(layout.firstBaseline)},\"bottom\":${number(layout.getLineBottom(0))}}}"
    })
    json.append("\n],\n")
    json.append("\"swatches\":[\n")
    json.append(SWATCHES.joinToString(",\n") { swatch ->
        val drawn = flat("the swatch \"${swatch.name}\"", swatch.x, SWATCH_Y, SWATCH, SWATCH)
        "{\"name\":${quote(swatch.name)},\"x\":${swatch.x},\"y\":$SWATCH_Y,\"size\":$SWATCH," +
            "\"layers\":[${swatch.layers.joinToString(",") { quote(it.word) }}],\"drawn\":${quote(hex6(drawn))}}"
    })
    json.append("\n],\n")
    // The page's own colour, read where nothing is drawn: the top-left 16 dp.
    json.append("\"paperDrawn\":${quote(hex6(flat("the page's corner", 0, 0, 16, 16)))},\n")
    json.append("\"fonts\":{${fonts.entries.joinToString(",") { "${quote(it.key)}:${quote(it.value)}" }}},\n")
    json.append("\"renderer\":${renderer()},\n")
    json.append("\"pixels\":{\"sha256\":${quote(sha256(rgba))},\"layout\":\"RGBA, 8 bits a channel, rows from the top\"}\n")
    json.append("}\n")
    return Triple(png, json.toString().toByteArray(Charsets.US_ASCII), sha256(rgba))
}

/** What drew the picture and how it sets text, read from the libraries themselves. */
@OptIn(ExperimentalTextApi::class)
private fun renderer(): String {
    val text = FontRasterizationSettings.PlatformDefault
    return "{\"name\":\"compose-skiko\"," +
        "\"skiko\":${quote(org.jetbrains.skiko.Version.skiko)},\"skia\":${quote(org.jetbrains.skiko.Version.skia)}," +
        "\"surface\":\"raster, N32 premultiplied (ImageComposeScene)\"," +
        "\"os\":${quote(System.getProperty("os.name"))},\"arch\":${quote(System.getProperty("os.arch"))}," +
        "\"smoothing\":${quote(text.smoothing.toString())},\"hinting\":${quote(text.hinting.toString())}," +
        "\"subpixelPositioning\":${text.subpixelPositioning},\"autoHintingForced\":${text.autoHintingForced}}"
}

private fun sha256(bytes: ByteArray): String = MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }

/** `#AARRGGBB`, as the look answered it. */
private fun argb(color: Color): String = "#%08X".format(color.toArgb())

/** `#RRGGBB`, as it came out on the opaque page. */
private fun hex6(rgb: Int): String = "#%06X".format(rgb)

/** A number a JSON reader takes: the shortest decimal that reads back as this float, whole numbers without a point. */
private fun number(value: Float): String {
    check(value.isFinite()) { "a measure that is not a number: $value" }
    return if (value == value.toInt().toFloat()) value.toInt().toString() else value.toString()
}

/** A JSON string in plain ASCII: every other character is a `\uXXXX` escape, as the parity fixtures write theirs. */
private fun quote(text: String): String = buildString {
    append('"')
    for (c in text) when {
        c == '"' -> append("\\\"")
        c == '\\' -> append("\\\\")
        c.code in 0x20..0x7e -> append(c)
        else -> append("\\u%04x".format(c.code))
    }
    append('"')
}
