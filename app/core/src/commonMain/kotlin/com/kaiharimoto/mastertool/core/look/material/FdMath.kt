package com.kaiharimoto.mastertool.core.look.material

/**
 * The trigonometry, `exp` and `pow` Material's goldens were made with: fdlibm's, which is what V8 runs (MATERIAL.md §9).
 * On the JVM and Android it is `StrictMath` (Android's is fdlibm too); in the browser it is the page's own `Math`. Platform
 * maths elsewhere is not bit-exact, and the goldens are held on the JVM.
 */
internal expect object FdMath {
    fun sin(x: Double): Double
    fun cos(x: Double): Double
    fun exp(x: Double): Double
    fun pow(x: Double, y: Double): Double
}
