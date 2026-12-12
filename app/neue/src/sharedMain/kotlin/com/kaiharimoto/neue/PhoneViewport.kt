package com.kaiharimoto.neue

/** Logical content bounds, excluding the desktop window's caption and border. */
data class PhoneViewport(val width: Int = 390, val height: Int = 780) {
    init {
        require(minOf(width, height) in 280..599 && maxOf(width, height) in 480..1280) {
            "Choose a phone size with a short edge of 280–599 dp and a long edge of 480–1280 dp."
        }
    }
    fun rotate() = PhoneViewport(height, width)
}
