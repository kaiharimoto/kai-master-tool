package com.kaiharimoto.neue.kit

import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.sp
import com.kaiharimoto.mastertool.core.text.Words
import com.kaiharimoto.neue.theme.LocalMuFonts
import com.kaiharimoto.neue.theme.LocalMuText
import com.kaiharimoto.neue.theme.Mu
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.MuType

/** Master UI's name for [NuText], until slice 8 moves its callers. */
@Composable
fun MuText(
    text: String,
    modifier: Modifier = Modifier,
    style: TextStyle = LocalMuText.current,
    color: Color = Color.Unspecified,
    maxLines: Int = Int.MAX_VALUE,
    align: TextAlign? = null,
) = NuText(text, modifier, style, color, maxLines, align)

/** Master UI's name for [NuText] with styled runs, until slice 8 moves its callers. */
@Composable
fun MuText(
    text: androidx.compose.ui.text.AnnotatedString,
    modifier: Modifier = Modifier,
    style: TextStyle = LocalMuText.current,
    color: Color = Color.Unspecified,
    maxLines: Int = Int.MAX_VALUE,
    inlineContent: Map<String, androidx.compose.foundation.text.InlineTextContent> = emptyMap(),
) = NuText(text, modifier, style, color, maxLines, inlineContent)

/**
 * The kit's plain text: [style] (one of [com.kaiharimoto.neue.theme.NuType]'s) in the current surface's ink unless told
 * otherwise. Chrome reads it through [Words], [Label] and [Title]; content that sets its own colour (a card's corner, the
 * dice's window, the World's boards) reads it here.
 */
@Composable
fun NuText(
    text: String,
    modifier: Modifier = Modifier,
    style: TextStyle = LocalMuText.current,
    color: Color = Color.Unspecified,
    maxLines: Int = Int.MAX_VALUE,
    align: TextAlign? = null,
) {
    val resolved = if (color != Color.Unspecified) color else style.color.takeIf { it != Color.Unspecified } ?: Nu.colors.ink
    BasicText(
        text = text,
        modifier = modifier,
        style = style.copy(color = resolved, textAlign = align ?: style.textAlign),
        maxLines = maxLines,
        overflow = if (maxLines == Int.MAX_VALUE) TextOverflow.Clip else TextOverflow.Ellipsis,
        softWrap = maxLines != 1,
    )
}

/** Styled text — bold, italic, code runs — in the current surface's ink (Ai's replies, 1.0.43). */
@Composable
fun NuText(
    text: androidx.compose.ui.text.AnnotatedString,
    modifier: Modifier = Modifier,
    style: TextStyle = LocalMuText.current,
    color: Color = Color.Unspecified,
    maxLines: Int = Int.MAX_VALUE,
    /** Pictures set in the line (a card's art before its name, in Ai World). */
    inlineContent: Map<String, androidx.compose.foundation.text.InlineTextContent> = emptyMap(),
) {
    val resolved = if (color != Color.Unspecified) color else style.color.takeIf { it != Color.Unspecified } ?: Nu.colors.ink
    BasicText(
        text = text,
        modifier = modifier,
        style = style.copy(color = resolved),
        maxLines = maxLines,
        overflow = if (maxLines == Int.MAX_VALUE) TextOverflow.Clip else TextOverflow.Ellipsis,
        inlineContent = inlineContent,
    )
}

/**
 * Master UI's micro caps, now the label voice of Neue UI (NEUE-UI §3, §14): 12 Medium, **as it is written** — never set in
 * capitals (no capitals for emphasis, §1 law 2). The source text was always sentence case, so nothing changes but the
 * treatment. Kept under its old name until slice 8 ([Label] is the new one).
 */
@Composable
fun Micro(
    text: String,
    modifier: Modifier = Modifier,
    color: Color = Mu.colors.ink70,
    size: TextUnit = 11.sp,
    maxLines: Int = 1,
    align: TextAlign? = null,
) {
    MuText(text, modifier, MuType.micro(LocalMuFonts.current, size), color, maxLines, align)
}

/**
 * Names that keep their own spelling inside capitals (1.0.45): the assistant's, so "Ai" the name is never set as "AI" the
 * letters (`MicroCaps`). The kit no longer sets words in capitals; what still does (the cursor until slice 2's triangle,
 * a page's own caps) reads it.
 */
val LocalKeepCase = androidx.compose.runtime.staticCompositionLocalOf<Set<String>> { emptySet() }

/** Mono, for data: counts, percentages, keys, indexes (§3). */
@Composable
fun Mono(
    text: String,
    modifier: Modifier = Modifier,
    color: Color = Mu.colors.ink45,
    size: TextUnit = 11.sp,
    align: TextAlign? = null,
) {
    MuText(text, modifier, MuType.mono(LocalMuFonts.current, size), color, maxLines = 1, align = align)
}

/** `01`, `02` — the family's signature (§3). */
@Composable
fun Numeral(n: Int, modifier: Modifier = Modifier, color: Color = Mu.colors.ink45) {
    Mono(n.toString().padStart(2, '0'), modifier, color)
}

@Composable
fun H1(text: String, modifier: Modifier = Modifier) =
    MuText(text, modifier, MuType.h1(LocalMuFonts.current), maxLines = 1)

@Composable
fun H2(text: String, modifier: Modifier = Modifier, maxLines: Int = 1) =
    MuText(text, modifier, MuType.h2(LocalMuFonts.current), maxLines = maxLines)

@Composable
fun Body(text: String, modifier: Modifier = Modifier, color: Color = Color.Unspecified, maxLines: Int = Int.MAX_VALUE) =
    MuText(text, modifier, MuType.body(LocalMuFonts.current), color, maxLines)

@Composable
fun RowText(text: String, modifier: Modifier = Modifier, color: Color = Color.Unspecified, maxLines: Int = 1) =
    MuText(text, modifier, MuType.row(LocalMuFonts.current), color, maxLines)

@Composable
fun Small(text: String, modifier: Modifier = Modifier, color: Color = Mu.colors.ink70, maxLines: Int = Int.MAX_VALUE) =
    MuText(text, modifier, MuType.small(LocalMuFonts.current), color, maxLines)

@Composable
fun Help(text: String, modifier: Modifier = Modifier, color: Color = Mu.colors.ink45, maxLines: Int = Int.MAX_VALUE) =
    MuText(text, modifier, MuType.help(LocalMuFonts.current), color, maxLines)

/**
 * A hint beside a label or a menu row, in the voice it is written in (kit §3, the 1.1.2 design review, finding 12):
 * a key, a count or a date in mono; prose ("100 unless the event sets another") in the sans at ink-45 — mono is
 * for data, never prose. `Words.isProse` decides.
 */
@Composable
fun Hint(text: String, modifier: Modifier = Modifier, color: Color = Mu.colors.ink45) {
    if (Words.isProse(text)) {
        MuText(text, modifier, MuType.help(LocalMuFonts.current), color, maxLines = 1)
    } else {
        Mono(text, modifier, color)
    }
}

/** A percentage the way the family writes one: `57%`, `<1%`, `>99%`, `100%` (one formatter, `Words.percent`). */
fun percent(p: Double): String = Words.percent(p)
