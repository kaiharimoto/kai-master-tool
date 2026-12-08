package com.kaiharimoto.mastertool.core.look.material

import kotlin.math.pow

/** The browser's: Kotlin's maths there. Material's goldens are held on the JVM; the Lounge offers Light and Dark first. */
internal actual object FdMath {
    actual fun sin(x: Double): Double = kotlin.math.sin(x)
    actual fun cos(x: Double): Double = kotlin.math.cos(x)
    actual fun exp(x: Double): Double = kotlin.math.exp(x)
    actual fun pow(x: Double, y: Double): Double = x.pow(y)
}
