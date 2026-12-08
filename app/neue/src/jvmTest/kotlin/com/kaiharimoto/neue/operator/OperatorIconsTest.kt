package com.kaiharimoto.neue.operator

import java.io.File
import java.nio.ByteBuffer
import kotlin.test.Test
import kotlin.test.assertEquals

/** The operator's icons are the mark's PNGs, each the size its name says, in the operator's own resources only. */
class OperatorIconsTest {
    @Test
    fun theIconsAreTheMarksPngsAtTheirSizes() {
        val folder = File("src/jvmMain/resources/operator")
        assertEquals(OperatorIcons.SIZES.map { "icon-$it.png" }.toSet(), folder.list()!!.toSet())
        OperatorIcons.SIZES.forEach { n ->
            val b = File(folder, "icon-$n.png").readBytes()
            assertEquals(0x89504E47.toInt(), ByteBuffer.wrap(b, 0, 4).int, "a PNG")
            val side = ByteBuffer.wrap(b, 16, 8).let { it.int to it.int }
            assertEquals(n to n, side, "icon-$n.png")
        }
        assertEquals(OperatorIcons.SIZES.map { "${it}x$it" }, OperatorIcons.all.map { it.sizes.single() })
    }
}
