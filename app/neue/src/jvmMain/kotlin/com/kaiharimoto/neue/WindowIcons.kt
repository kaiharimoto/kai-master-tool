package com.kaiharimoto.neue

import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.painter.Painter
import androidx.compose.ui.res.painterResource
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences

/*
 * The windows' icons, named (NEUE-UI §16; the lead's ruling, 2026-12-08): the app's mark as a picture for the system's title
 * bar, taskbar and Dock — Ai's mark (kai, 2026-12-08: "the app icon itself though should be Ai"), the basic one only while
 * Ai is disabled. This file reads only those pictures; nothing in the app's own pages is an icon.
 */

private const val BASIC_ICON = "icons/neue.png"

/** The window's icon for [logo] (`NeuePreferences.logoInForce`): Ai's mark, drawn by `docs/neue-ui/mark/make_mark.py --app`, or the basic one. */
internal fun windowIcon(logo: String): String =
    if (logo == NeuePreferences.LOGO_AI) "icons/neue-ai.png" else BASIC_ICON

/** The basic mark, for the windows that do not follow the logo (the slides' and the audience's). */
@Composable
internal fun basicWindowIcon(): Painter = painterResource(BASIC_ICON)

/** The main window's icon for [logo], and with it the taskbar's. */
@Composable
internal fun logoWindowIcon(logo: String): Painter = painterResource(windowIcon(logo))
