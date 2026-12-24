package com.kaiharimoto.mastertool.core.update

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull

/** An update is the very file GitHub published, or it is not installed. */
class ReleaseAssetTest {
    private val sum = "0123456789abcdef".repeat(4)
    private fun asset(digest: String?) = ReleaseAsset("a.msi", "https://example.org/a.msi", 1, digest)

    @Test
    fun onlyThePublishedBytesWillDo() {
        assertNull(asset("sha256:$sum").problem(sum))
        assertNull(asset("sha256:${sum.uppercase()}").problem(sum))
        assertNotNull(asset("sha256:$sum").problem(sum.replaceFirst('0', '1')))
        assertNotNull(asset("sha256:$sum").problem(""))
    }

    @Test
    fun aFileWithNoSumIsNotTaken() {
        for (digest in listOf(null, "", sum, "sha512:$sum", "sha256:", "sha256:${sum.drop(1)}", "sha256:${sum.drop(1)}g")) {
            assertNull(asset(digest).sha256, "$digest")
            assertNotNull(asset(digest).problem(sum), "$digest")
        }
        assertEquals(sum, asset("sha256:$sum").sha256)
    }
}
