package com.kaiharimoto.neue.companion

import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import com.kaiharimoto.mastertool.core.motion.Tilt
import com.kaiharimoto.mastertool.core.motion.TiltFilter

/** Called only while a single printed face is visible with foil enabled. Read in the card's draw phase. */
@Composable
internal expect fun rememberCompanionTilt(): State<Tilt?>

/**
 * Relative orientation from a row-major device-to-world rotation matrix. Use the normal of the
 * screen as held when the card opened instead of world gravity. Even a phone held vertically
 * responds to turning the card left or right. TiltFilter supplies the app's usual damping and rest.
 */
internal class CompanionTilt {
    private val filter = TiltFilter()
    private var turns = -1
    private var x = 0f
    private var y = 0f
    private var z = 0f

    fun sample(matrix: FloatArray, rotation: Int, seconds: Float): Tilt {
        fun project(column: Int) = x * matrix[column] + y * matrix[column + 3] + z * matrix[column + 6]
        if (rotation != turns || seconds <= 0f || seconds > 0.5f || project(2) < 0.5f) {
            turns = rotation
            x = matrix[2]
            y = matrix[5]
            z = matrix[8]
            filter.reset()
        }
        return filter.feed(project(0), project(1), project(2), rotation, seconds)
    }
}
