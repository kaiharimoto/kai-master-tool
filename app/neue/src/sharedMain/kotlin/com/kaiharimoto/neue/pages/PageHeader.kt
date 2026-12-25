package com.kaiharimoto.neue.pages

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.shell.barClaim
import com.kaiharimoto.neue.theme.NuGrid

/**
 * A page's head (NEUE-UI §7): on the desk, its subject and actions stand in the window's bar — the subject in Title on the
 * deck's edge, the actions on the right — and the page's first line starts directly under the bar, so nothing is drawn
 * here. The page's numeral and name are the bar's already. On a phone, whose bar names the page, the subject and the
 * actions are the page's first lines, wrapping, 16 from the edges. [numeral] and [title] are kept for where no bar is.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun PageHeader(
    numeral: Int?,
    title: String,
    subtitle: String? = null,
    /** A line in Label after the subject in the bar (board `03-settings`: `Stored on this computer · v1.2`). */
    detail: String? = null,
    /** The page's width under which its subject and actions stand on it: more for a page with more to say in the bar, and as the letters are larger. */
    barRoom: Dp = 600.dp,
    actions: @Composable RowScope.() -> Unit = {},
) {
    val phone = LocalPhone.current
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        // A phone (v1.3.5), and a phone lying down: 800 wide but 320 tall, where the desk's header took a third of the
        // height and a filling field in an unwrapped row left Import and New deck no width (the red team, 2026-10).
        if (phone || maxWidth < barRoom * LocalDensity.current.fontScale) {
            Column(
                Modifier.fillMaxWidth().padding(start = NuGrid.phoneMargin, end = NuGrid.phoneMargin, top = NuGrid.unit * 3, bottom = NuGrid.unit * 3),
                verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2),
            ) {
                if (subtitle != null) Words(subtitle, quiet = true)
                if (detail != null) Label(detail, quiet = true)
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(NuGrid.phoneGutter),
                    verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2),
                    itemVerticalAlignment = Alignment.CenterVertically,
                    content = actions,
                )
            }
            return@BoxWithConstraints
        }
        if (barClaim(subtitle, actions, detail)) return@BoxWithConstraints
        // No bar to stand in (a page drawn alone): the same line, at the page's top.
        Row(
            Modifier.fillMaxWidth().padding(horizontal = NuGrid.margin, vertical = NuGrid.unit * 3),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter),
        ) {
            Title(subtitle ?: title, Modifier.weight(1f))
            actions()
        }
    }
}

/**
 * [start] at one end of a line and [end] at the other, each a row [gap] apart, [middle] in what they leave; where they do not
 * both fit, [end] has a line of its own under it, so that the last of a row's controls are never without a width.
 */
@Composable
fun EndsOrLines(gap: Dp, start: @Composable RowScope.() -> Unit, middle: @Composable () -> Unit = {}, end: @Composable RowScope.() -> Unit) {
    val part: @Composable (@Composable RowScope.() -> Unit) -> Unit = { words ->
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(gap), content = words)
    }
    Layout(contents = listOf({ part(start) }, { Box { middle() } }, { part(end) }), modifier = Modifier.fillMaxWidth()) { (first, between, last), room ->
        val apart = gap.roundToPx()
        val free = Constraints(maxWidth = room.maxWidth)
        val whole = first.first().maxIntrinsicWidth(Constraints.Infinity) + last.first().maxIntrinsicWidth(Constraints.Infinity) + 2 * apart <= room.maxWidth
        val a = first.first().measure(free)
        val c = last.first().measure(free)
        val left = (room.maxWidth - a.width - (if (whole) c.width + apart else 0) - apart).coerceAtLeast(0)
        val b = between.first().measure(Constraints(minWidth = left, maxWidth = left))
        val line = maxOf(a.height, b.height, if (whole) c.height else 0)
        val under = if (whole) 0 else NuGrid.unit.roundToPx() + c.height
        layout(room.maxWidth, line + under) {
            a.place(0, Alignment.CenterVertically.align(a.height, line))
            b.place(a.width + apart, Alignment.CenterVertically.align(b.height, line))
            c.place(room.maxWidth - c.width, if (whole) Alignment.CenterVertically.align(c.height, line) else line + NuGrid.unit.roundToPx())
        }
    }
}

/** How long ago, the family's way: `just now`, `5m ago`, `3h ago`, `2d ago`, then a date. */
fun ago(epochMs: Long, now: Long): String {
    val s = (now - epochMs) / 1000
    return when {
        s < 60 -> "just now"
        s < 3600 -> "${s / 60}m ago"
        s < 86_400 -> "${s / 3600}h ago"
        s < 86_400 * 14 -> "${s / 86_400}d ago"
        else -> java.time.Instant.ofEpochMilli(epochMs).atZone(java.time.ZoneId.systemDefault()).toLocalDate().toString()
    }
}
