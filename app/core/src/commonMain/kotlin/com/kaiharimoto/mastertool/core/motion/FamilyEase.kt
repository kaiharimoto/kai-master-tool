package com.kaiharimoto.mastertool.core.motion

/**
 * The family's one easing, `cubic-bezier(0.2, 0, 0, 1)` (Master UI §7), at [t] in 0..1. Kept for what still moves on it —
 * Ai World's avatar walking its path (`AvatarPath`) — since the cursor that carried it (Crop caption) is gone (Neue UI).
 */
object FamilyEase {
    fun ease(t: Float): Float {
        val p = t.coerceIn(0f, 1f)
        // Solve the bezier's x for its parameter, then read y.
        var u = p
        repeat(8) {
            val x = bez(u, 0.2f, 0f) - p
            val dx = bezD(u, 0.2f, 0f)
            if (kotlin.math.abs(dx) < 1e-6f) return@repeat
            u = (u - x / dx).coerceIn(0f, 1f)
        }
        return bez(u, 0f, 1f)
    }

    private fun bez(u: Float, p1: Float, p2: Float): Float {
        val v = 1f - u
        return 3f * v * v * u * p1 + 3f * v * u * u * p2 + u * u * u
    }

    private fun bezD(u: Float, p1: Float, p2: Float): Float {
        val v = 1f - u
        return 3f * v * v * p1 + 6f * v * u * (p2 - p1) + 3f * u * u * (1f - p2)
    }
}
