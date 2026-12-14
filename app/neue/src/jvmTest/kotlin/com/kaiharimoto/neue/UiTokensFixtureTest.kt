package com.kaiharimoto.neue

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.unit.Dp
import com.kaiharimoto.neue.theme.NuColors
import com.kaiharimoto.neue.theme.NuFonts
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuMotion
import com.kaiharimoto.neue.theme.NuType
import com.kaiharimoto.neue.theme.ink06
import com.kaiharimoto.neue.theme.ink12
import com.kaiharimoto.neue.theme.ink25
import java.io.File
import java.security.MessageDigest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.fail

/**
 * `fixtures/ui/tokens.json` is Neue UI's tokens as the Rust rewrite reads them (`docs/rust/R0.md`): the three looks'
 * colours, standard and at High contrast, the type scale, the grid, motion's times and the two cuts of the family by
 * their hashes. This test holds the file to Kotlin, the way `ParityFixturesTest` holds `fixtures/parity`:
 *
 * - with no variable set it compares the committed file, byte for byte, with what this build answers. A difference is
 *   a failure that says how to write the file again, so a token that moves is seen and reaches Rust in the same commit;
 * - with `NEUE_UI_TOKENS_WRITE=1` it writes the file.
 *
 * Colours and whole numbers only, so the file is the same on every system. What depends on the host (a line's width,
 * a picture) is the specimen's (`tools/shoot.sh --specimen=r0`), never this file's.
 */
class UiTokensFixtureTest {
    private val file = File("../../fixtures/ui/tokens.json")
    private val fonts = File("../table/src/commonMain/composeResources/font")

    @Test
    fun theTokensFileIsWhatKotlinAnswers() {
        val now = tokens()
        if (System.getenv("NEUE_UI_TOKENS_WRITE") == "1") {
            file.parentFile.mkdirs()
            file.writeBytes(now.toByteArray(Charsets.US_ASCII))
            println("ui tokens: written to ${file.canonicalPath}")
            return
        }
        if (!file.isFile) fail("there is no ${file.path}.\n$HOW")
        assertEquals(now, file.readBytes().toString(Charsets.US_ASCII), "${file.path} is not what Kotlin answers.\n$HOW")
    }

    private fun tokens(): String = buildString {
        append("{\n")
        append("\"format\":1,\n")
        append("\"kotlin\":\"NuColors.of, NuType, NuGrid and NuMotion (app/table/src/commonMain/kotlin/com/kaiharimoto/neue/theme)\",\n")
        append("\"looks\":{\n")
        append(
            NuLook.entries.flatMap { look -> listOf(false, true).map { high -> look to high } }.joinToString(",\n") { (look, high) ->
                val c = NuColors.of(look, high)
                val colours = listOf(
                    "paper" to c.paper, "ink" to c.ink, "quiet" to c.quiet, "selection" to c.selection, "veil" to c.veil, "caret" to c.caret,
                    "ink25" to c.ink25, "ink12" to c.ink12, "ink06" to c.ink06,
                )
                "\"${look.name.lowercase()}${if (high) "-high" else ""}\":{\"dark\":${c.isDark}," +
                    colours.joinToString(",") { (name, colour) -> "\"$name\":\"${argb(colour)}\"" } + "}"
            },
        )
        append("\n},\n")
        // The styles' numbers do not depend on the family, so a placeholder family reads them without a composition.
        val family = NuFonts(FontFamily.SansSerif, FontFamily.Monospace, "sans-serif")
        val styles = listOf(
            Triple("label", MEDIUM, NuType.label(family)),
            Triple("text", REGULAR, NuType.text(family)),
            Triple("textMedium", MEDIUM, NuType.textMedium(family)),
            Triple("title", REGULAR, NuType.title(family)),
        )
        append("\"type\":{\n")
        append(styles.joinToString(",\n") { (name, font, style) -> "\"$name\":${style(name, font, style)}" })
        append("\n},\n")
        append("\"fonts\":{\n")
        append(
            listOf(REGULAR, MEDIUM).joinToString(",\n") { name ->
                val bytes = File(fonts, name).readBytes()
                "\"$name\":{\"bytes\":${bytes.size},\"sha256\":\"${sha256(bytes)}\"}"
            },
        )
        append("\n},\n")
        val grid = listOf(
            "unit" to NuGrid.unit, "line" to NuGrid.line, "module" to NuGrid.module, "gutter" to NuGrid.gutter, "margin" to NuGrid.margin,
            "pane" to NuGrid.pane, "bar" to NuGrid.bar, "phoneMargin" to NuGrid.phoneMargin, "phoneGutter" to NuGrid.phoneGutter,
            "rail" to NuGrid.rail, "strip" to NuGrid.strip, "railRow" to NuGrid.railRow,
        )
        append("\"grid\":{")
        append(grid.joinToString(",") { (name, dp) -> "\"$name\":${whole(dp)}" })
        append(",\"phoneColumns\":${NuGrid.PHONE_COLUMNS}},\n")
        append("\"motion\":{\"fast\":${NuMotion.FAST},\"base\":${NuMotion.BASE},\"slow\":${NuMotion.SLOW},\"page\":${NuMotion.PAGE},\"panel\":${NuMotion.PANEL}}\n")
        append("}\n")
    }

    private fun style(name: String, font: String, style: TextStyle): String {
        val weight = style.fontWeight?.weight ?: fail("$name has no weight")
        if (!style.fontSize.isSp || !style.lineHeight.isSp) fail("$name is not set in sp")
        val size = style.fontSize.value
        val leading = style.lineHeight.value
        if (size != size.toInt().toFloat() || leading != leading.toInt().toFloat()) fail("$name is $size / $leading: not whole numbers")
        // Tracking is em or nothing; in em it is written in thousandths, so the file holds no decimal.
        val tracking = style.letterSpacing
        val thousandths = when {
            tracking.isEm -> Math.round(tracking.value * 1000f)
            tracking.value == 0f -> 0
            else -> fail("$name is tracked in sp")
        }
        if (tracking.isEm && thousandths / 1000f != tracking.value) fail("$name's tracking ${tracking.value} em is not whole thousandths")
        val leadingStyle = style.lineHeightStyle ?: fail("$name has no line height style")
        if (leadingStyle.alignment != LineHeightStyle.Alignment.Center || leadingStyle.trim != LineHeightStyle.Trim.None) {
            fail("$name's line height is no longer centred and untrimmed: $leadingStyle")
        }
        return "{\"font\":\"$font\",\"weight\":$weight,\"size\":${size.toInt()},\"lineHeight\":${leading.toInt()}," +
            "\"letterSpacingThousandthsOfEm\":$thousandths,\"lineHeightAlignment\":\"center\",\"lineHeightTrim\":\"none\"}"
    }

    private fun whole(dp: Dp): Int {
        if (dp.value != dp.value.toInt().toFloat()) fail("$dp is not a whole number of dp")
        return dp.value.toInt()
    }

    /** `#AARRGGBB`, the colour as its eight-bit channels: what a look's alpha comes to once it is a pixel's. */
    private fun argb(colour: Color): String = "#%08X".format(colour.toArgb())

    private fun sha256(bytes: ByteArray): String = MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }

    private companion object {
        const val REGULAR = "guide_instrumentsans_regular.ttf"
        const val MEDIUM = "guide_instrumentsans_medium.ttf"
        const val HOW = "If the tokens were meant to change, write the file again and commit it with the change:\n" +
            "  cd app && NEUE_UI_TOKENS_WRITE=1 ./gradlew -Pmastertool.android=true :neue:jvmTest --tests 'com.kaiharimoto.neue.UiTokensFixtureTest'\n" +
            "The Rust rewrite reads this file (docs/rust/R0.md), and its specimen is drawn again with tools/shoot.sh --specimen=r0."
    }
}
