package com.kaiharimoto.mastertool.core.look.material

/** fdlibm, as V8 runs it: `StrictMath` (on Android too). */
internal actual object FdMath {
    actual fun sin(x: Double): Double = StrictMath.sin(x)
    actual fun cos(x: Double): Double = StrictMath.cos(x)
    actual fun exp(x: Double): Double = StrictMath.exp(x)
    actual fun pow(x: Double, y: Double): Double = StrictMath.pow(x, y)
}
