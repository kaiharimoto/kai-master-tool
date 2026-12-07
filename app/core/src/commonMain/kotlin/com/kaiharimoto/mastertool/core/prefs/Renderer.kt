package com.kaiharimoto.mastertool.core.prefs

import com.kaiharimoto.mastertool.core.update.DesktopOs

/**
 * What draws the desktop's windows: the person's choice ([NeuePreferences.renderer]) as Skiko's `skiko.renderApi`
 * system property, set before the first window opens (`docs/PERFORMANCE.md` §1). Skiko falls back on its own when the
 * one asked for cannot start, so a choice the computer lacks costs the choice, never the window.
 */
object Renderer {
    const val AUTO = "auto"
    const val DIRECT3D = "direct3d"
    const val OPENGL = "opengl"
    const val SOFTWARE = "software"

    /** Every choice, in the order Settings offers them. */
    val ALL = listOf(AUTO, DIRECT3D, OPENGL, SOFTWARE)

    /**
     * The choices [os] can have: Direct3D is Windows' alone, and the Mac draws with Metal or in software. ANGLE is not
     * offered: Skiko needs a runtime of its own for it, which the installers do not carry.
     */
    fun offered(os: DesktopOs): List<String> = when (os) {
        DesktopOs.WINDOWS -> ALL
        DesktopOs.MAC -> listOf(AUTO, SOFTWARE)
        else -> listOf(AUTO, OPENGL, SOFTWARE)
    }

    /**
     * The system properties that make [choice] on [os]: empty for `auto` or a choice [os] cannot have, so Skiko chooses.
     */
    fun properties(choice: String, os: DesktopOs): Map<String, String> {
        val c = choice.trim().lowercase()
        if (c !in offered(os) || c == AUTO) return emptyMap()
        return when (c) {
            DIRECT3D -> mapOf("skiko.renderApi" to "DIRECT3D")
            OPENGL -> mapOf("skiko.renderApi" to "OPENGL")
            SOFTWARE -> mapOf("skiko.renderApi" to "SOFTWARE")
            else -> emptyMap()
        }
    }

    /** Words for Settings and the log. */
    fun label(choice: String): String = when (choice.trim().lowercase()) {
        DIRECT3D -> "Direct3D"
        OPENGL -> "OpenGL"
        SOFTWARE -> "Software"
        else -> "Automatic"
    }
}
