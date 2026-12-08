package com.kaiharimoto.neue.ai.chessy

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import com.kaiharimoto.mastertool.core.ai.avatar.Expression
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyLine
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.MuText
import com.kaiharimoto.neue.theme.LocalMuFonts
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuType

/**
 * chessy's line where her name and ears mark stood in chrome (NEUE-UI §15, board `24-chessy`): `chessy:~$ (=^·ω·^=)█` in
 * JetBrains Mono, her mood's emoticon read from [LocalChessy] — so it changes only when her mood does, one frame each time.
 * 14 in the bar and the panel's head; [byline] is a reply's, 12 Medium; [short] is the phone's bar, `~$ (=^·ω·^=)█`. Still:
 * the caret is drawn and never blinks. A screen reader hears her name, never a face's punctuation.
 */
@Composable
fun ChessyLineText(
    modifier: Modifier = Modifier,
    byline: Boolean = false,
    short: Boolean = LocalPhone.current,
    mood: Expression? = null,
) {
    val shown = mood ?: LocalChessy.current?.mood?.invoke() ?: Expression.IDLE
    val f = LocalMuFonts.current
    val style = if (byline) NuType.code(f, 12.sp, leading = 16f / 12f).copy(fontWeight = FontWeight.Medium) else NuType.code(f)
    MuText(
        ChessyLine.line(shown, short),
        modifier.clearAndSetSemantics { contentDescription = ChessyLine.SPOKEN },
        style,
        Nu.colors.ink,
        maxLines = 1,
    )
}

/** Her emoticon alone, for a spot that had her ears mark and no name beside it (a cue's mark, the World's taskbar). */
@Composable
fun ChessyFaceText(modifier: Modifier = Modifier, mood: Expression? = null) {
    val shown = mood ?: LocalChessy.current?.mood?.invoke() ?: Expression.IDLE
    val f = LocalMuFonts.current
    MuText(
        ChessyLine.of(shown),
        modifier.clearAndSetSemantics { contentDescription = ChessyLine.SPOKEN },
        NuType.code(f, 12.sp, leading = 16f / 12f).copy(fontWeight = FontWeight.Medium),
        Nu.colors.ink,
        maxLines = 1,
    )
}
