package com.kaiharimoto.neue

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Window
import androidx.compose.ui.window.WindowPosition
import androidx.compose.ui.window.rememberWindowState
import com.kaiharimoto.neue.operator.PhoneGrab
import com.kaiharimoto.neue.operator.WindowSight
import java.awt.GraphicsEnvironment
import kotlin.math.roundToInt

/** Share the live model. Only the main window owns startup, sync, the operator, autosave and shutdown. */
@Composable
internal fun PhonePreview(h: NeueHolders, view: PhoneViewport, host: java.awt.Window?) {
    val phone = h.phoneView
    val bounds = remember(host) {
        val screen = host?.graphicsConfiguration
        if (screen == null) GraphicsEnvironment.getLocalGraphicsEnvironment().maximumWindowBounds
        else java.awt.Rectangle(screen.bounds).apply {
            val insets = java.awt.Toolkit.getDefaultToolkit().getScreenInsets(screen)
            x += insets.left
            y += insets.top
            width -= insets.left + insets.right
            height -= insets.top + insets.bottom
        }
    }
    // Fit a tall handset onto a laptop screen without changing its dp breakpoints.
    val scale = minOf(1f, (bounds.width - 32f) / view.width, (bounds.height - 64f) / view.height).coerceAtLeast(0.25f)
    val width = (view.width * scale).roundToInt()
    val height = (view.height * scale).roundToInt()
    val state = rememberWindowState(
        size = DpSize(width.dp, height.dp),
        position = WindowPosition((bounds.x + bounds.width - width - 20).dp, (bounds.y + 8).dp),
    )
    Window(
        onCloseRequest = { h.neue.preview = null },
        title = "Neue Master Tool · Phone preview · ${view.width} × ${view.height}",
        state = state,
        resizable = false,
        onPreviewKeyEvent = phone::onKey,
    ) {
        DisposableEffect(window) {
            WindowSight.phone = window
            onDispose {
                if (WindowSight.phone === window) WindowSight.phone = null
                phone.keysLost()
                phone.windowGone()
            }
        }
        LaunchedEffect(view, window) {
            val inset = window.insets
            val w = width + inset.left + inset.right
            val h2 = height + inset.top + inset.bottom
            state.size = DpSize(w.dp, h2.dp)
            val x = window.x.coerceIn(bounds.x, maxOf(bounds.x, bounds.x + bounds.width - w))
            val y = window.y.coerceIn(bounds.y, maxOf(bounds.y, bounds.y + bounds.height - h2))
            state.position = WindowPosition(x.dp, y.dp)
        }
        val base = LocalDensity.current
        CompositionLocalProvider(LocalDensity provides Density(base.density * scale, base.fontScale)) {
            PhoneGrab.Surface { NeueRoot(phone, launchEffects = false) }
        }
    }
}
