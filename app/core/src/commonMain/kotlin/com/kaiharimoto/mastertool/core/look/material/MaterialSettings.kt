package com.kaiharimoto.mastertool.core.look.material

import kotlinx.serialization.Serializable

/**
 * Material's settings in the design page's round-five shape (MATERIAL.md §11, `material/golden/cases.json`'s `settings`),
 * every default kai's choice of 2026-12-08 ([KAI]). Stored as `NeuePreferences.material`: a field with a default, read with
 * unknown keys ignored, so the page's line reads straight in. Only what `material.js` reads changes a pixel; the rest is kept
 * so the line round-trips.
 */
@Serializable
data class MaterialSettings(
    val round: Int = 5,
    val structure: String = "halftone",
    val ambient: String = "weather",
    val react: Reactions = Reactions(),
    val character: Double = 1.0,
    val palette: String = "own",
    val colourTime: String = "fixed",
    val tint: Double = 0.0,
    val farScale: Double = 4.0,
    val boldness: Double = 0.31,
    val cell: Double = 2.0,
    val pixel: Double = 1.0,
    val specks: Double = 0.055,
    val intensity: Double = 1.0,
    val speed: Double = 2.2,
    val inkA: Ink = Ink(147.0, 0.02),
    val inkB: Ink = Ink(320.0, 0.016),
    val ground: Double = 0.3,
    val bandHue: Double = 0.0,
    val band: Band = Band(),
    val words: String = "none",
    val rule: String = "7",
    val quiet: Double = 0.62,
) {
    /** A reaction to the pointer: on or off, its strength `s` and its reach `r` in dp. */
    @Serializable
    data class Reaction(val on: Boolean = true, val s: Double = 1.0, val r: Double = 0.0)

    /** kai's three: the layers part by depth, a wake behind the pointer, the ground lit round it. */
    @Serializable
    data class Reactions(
        val part: Reaction = Reaction(true, 1.0, 0.0),
        val wake: Reaction = Reaction(true, 0.6, 400.0),
        val light: Reaction = Reaction(true, 1.0, 400.0),
    )

    /** An ink in OKLab: its hue in degrees and its chroma. */
    @Serializable
    data class Ink(val hue: Double = 0.0, val chroma: Double = 0.0)

    /** The band: every so many seconds of field time, its width as a share of the window, its angle, its strength. */
    @Serializable
    data class Band(val every: Double = 40.0, val width: Double = 0.4, val angle: Double = 0.0, val strength: Double = 1.0)

    companion object {
        /** kai's choice (MATERIAL.md §0). */
        val KAI = MaterialSettings()
    }
}
