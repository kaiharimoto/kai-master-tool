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
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.LocalNuText
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuType

/**
 * The kit's plain text: [style] (one of [com.kaiharimoto.neue.theme.NuType]'s) in the current surface's ink unless told
 * otherwise. Chrome reads it through [Words], [Label] and [Title]; content that sets its own colour (a card's corner, the
 * dice's window, the World's boards) reads it here.
 */
@Composable
fun NuText(
    text: String,
    modifier: Modifier = Modifier,
    style: TextStyle = LocalNuText.current,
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
    style: TextStyle = LocalNuText.current,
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
 * Names that keep their own spelling inside capitals (1.0.45): the assistant's, so "Ai" the name is never set as "AI" the
 * letters (`MicroCaps`). The kit no longer sets words in capitals; what still does (the cursor until slice 2's triangle,
 * a page's own caps) reads it.
 */
val LocalKeepCase = androidx.compose.runtime.staticCompositionLocalOf<Set<String>> { emptySet() }

/** A percentage the way the family writes one: `57%`, `<1%`, `>99%`, `100%` (one formatter, `Words.percent`). */
fun percent(p: Double): String = Words.percent(p)
