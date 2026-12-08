package com.kaiharimoto.neue.shell

import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Dp
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.neue.ai.avatar.AiMark
import com.kaiharimoto.neue.ai.chessy.LocalChessy
import com.kaiharimoto.neue.theme.Nu

/**
 * The app's logo where it stands (NEUE-UI §16): Ai's still mark — the real traced art, drawn once, no frame loop — or the
 * family's basic mark, as [NeuePreferences.logoInForce] says (basic whenever Ai is disabled). Ai's own mark even while
 * Chessy is the assistant: the app's logo is Ai, and her line is hers.
 */
@Composable
fun AppLogo(prefs: NeuePreferences, size: Dp, modifier: Modifier = Modifier) {
    if (prefs.logoInForce() == NeuePreferences.LOGO_AI) {
        CompositionLocalProvider(LocalChessy provides null) { AiMark(size, modifier, name = "Neue Master Tool") }
    } else {
        Mark(size, ink = Nu.colors.ink, paper = Nu.colors.paper, modifier = modifier)
    }
}
