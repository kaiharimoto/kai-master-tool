package com.kaiharimoto.neue.pages

import androidx.compose.foundation.layout.Arrangement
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
    /** The page's width under which its subject and actions stand on it: more for a page with more to say in the bar. */
    barRoom: Dp = 600.dp,
    actions: @Composable RowScope.() -> Unit = {},
) {
    val phone = LocalPhone.current
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        // A phone (v1.3.5), and a phone lying down: 800 wide but 320 tall, where the desk's header took a third of the
        // height and a filling field in an unwrapped row left Import and New deck no width (the red team, 2026-10).
        if (phone || maxWidth < barRoom) {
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
