package com.kaiharimoto.neue.world.type

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextAlign
import com.kaiharimoto.mastertool.core.ai.text.MicroCaps
import com.kaiharimoto.neue.kit.LocalKeepCase
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.MuText
import com.kaiharimoto.neue.theme.LocalMuFonts
import com.kaiharimoto.neue.theme.Mu

/*
 * The words the World's paint sets (NEUE-UI §11: Ai's computer, drawn as a picture of one): a board's notes, ticks and
 * table cells in `WorldPaint.kt`, and the avatar's plate in `desk/DeskAvatar.kt`, in the World's own tiers ([WorldType]).
 * Content keeps its look, so these keep theirs. The World's chrome — the windows' bars, the taskbar, the launcher, every
 * app's own rows — sets its words with Neue UI's kit (Words, Label, Title) and never these.
 */

/** Body: prose, a row's words, a table's cell. Ink by default. */
@Composable
fun Body(text: String, modifier: Modifier = Modifier, color: Color = Mu.colors.ink, maxLines: Int = Int.MAX_VALUE, align: TextAlign? = null) =
    MuText(text, modifier, WorldType.body(LocalMuFonts.current, LocalPhone.current), color, maxLines, align)

/** Label: the line under a row — a source, a hint, a count. Ink-70 by default: read, but after the row. */
@Composable
fun Small(text: String, modifier: Modifier = Modifier, color: Color = Mu.colors.ink70, maxLines: Int = Int.MAX_VALUE) =
    MuText(text, modifier, WorldType.label(LocalMuFonts.current, LocalPhone.current), color, maxLines)

/** A hint, an empty state's words: the label tier (the kit's 11 sp help text is below the World's floor). */
@Composable
fun Help(text: String, modifier: Modifier = Modifier, color: Color = Mu.colors.ink70, maxLines: Int = Int.MAX_VALUE) =
    MuText(text, modifier, WorldType.label(LocalMuFonts.current, LocalPhone.current), color, maxLines)

/** A number in data, an address: [data] is the chart's tier, for ticks beside their marks. */
@Composable
fun Mono(text: String, modifier: Modifier = Modifier, color: Color = Mu.colors.ink70, data: Boolean = false, align: TextAlign? = null, maxLines: Int = 1) {
    val f = LocalMuFonts.current
    MuText(text, modifier, if (data) WorldType.data(f) else WorldType.mono(f, LocalPhone.current), color, maxLines, align)
}

/** A board's kind or a column's head, in the paint's small capitals. Never a sentence, never a file's name. */
@Composable
fun Micro(text: String, modifier: Modifier = Modifier, color: Color = Mu.colors.ink70, maxLines: Int = 1, align: TextAlign? = null) =
    MuText(MicroCaps.of(text, LocalKeepCase.current), modifier, WorldType.micro(LocalMuFonts.current), color, maxLines, align)
