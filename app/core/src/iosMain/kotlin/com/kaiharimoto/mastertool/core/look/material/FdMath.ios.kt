package com.kaiharimoto.mastertool.core.look.material

import kotlin.math.pow

/** The platform's maths: not fdlibm, so not bit-exact with the goldens, which are held on the JVM. */
internal actual object FdMath {
    actual fun sin(x: Double): Double = kotlin.math.sin(x)
    actual fun cos(x: Double): Double = kotlin.math.cos(x)
    actual fun exp(x: Double): Double = kotlin.math.exp(x)
    actual fun pow(x: Double, y: Double): Double = x.pow(y)
}
