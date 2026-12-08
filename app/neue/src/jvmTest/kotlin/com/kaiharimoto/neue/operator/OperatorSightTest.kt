package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.operator.OperatorTools
import com.kaiharimoto.mastertool.core.operator.ShotBox
import com.kaiharimoto.mastertool.core.operator.SightNode
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * `docs/operator/REDTEAM.md` S7 through the operator's host: a part of the window, what moved since an earlier picture, and
 * the window's tree — each in the window's pixels, and no key in any of them.
 */
class OperatorSightTest {
    /** A desk whose window is 400×200, white, with whatever [paint] draws on it, and a tree with a planted key in a name. */
    private class SeeingDesk(private val fake: FakeDesk = FakeDesk()) : OperatorDesk by fake {
        var paint: (Int, Int) -> Int = { _, _ -> -1 }

        override suspend fun shot(crop: ShotBox?): Result<Shot> {
            val part = crop ?: ShotBox(0, 0, 400, 200)
            val pixels = IntArray(part.w * part.h) { i -> paint(part.x + i % part.w, part.y + i / part.w) }
            return Result.success(Shot(byteArrayOf(-1, -40, -1), 400, 200, crop, pixels, part.w, part.h))
        }

        override suspend fun tree(): Result<SightNode> = Result.success(
            SightNode(
                "frame", "Neue Master Tool",
                children = listOf(
                    SightNode("push button", "Save", bounds = ShotBox(10, 10, 60, 24)),
                    SightNode("text", "pasted ${FakeDesk.SECRET} by mistake", bounds = ShotBox(10, 40, 200, 20)),
                ),
            ),
        )
    }

    private fun call(host: OperatorHost, name: String, input: String = "{}") = runBlocking {
        host.call(Part.ToolUse("t", name, Json.parseToJsonElement(input).jsonObject))
    }

    @Test
    fun aPartOfTheWindowAndWhatMovedSinceInTheWindowsPixels() {
        val desk = SeeingDesk()
        val host = OperatorHost(desk)
        val first = call(host, OperatorTools.SCREENSHOT, """{"crop":{"x":100,"y":50,"w":200,"h":100}}""")
        assertFalse(first.isError, first.content)
        assertTrue("shot-1" in first.content && "400×200" in first.content && "(100,50 200×100)" in first.content, first.content)
        assertEquals(1, first.pictures.size)
        // A button at (140..159, 60..79) of the window turns black.
        desk.paint = { x, y -> if (x in 140..159 && y in 60..79) 0xFF000000.toInt() else -1 }
        val second = call(host, OperatorTools.SCREENSHOT, """{"crop":{"x":100,"y":50,"w":200,"h":100},"compare_to":"shot-1"}""")
        assertTrue("Since shot-1: Changed" in second.content, second.content)
        // Said in the window's pixels: the part's corner added back. The region is the cells (16 a side) round the change.
        val region = Regex("""\((\d+),(\d+) (\d+)×(\d+)\)""").findAll(second.content.substringAfter("Since shot-1")).first().groupValues.drop(1).map { it.toInt() }
        assertTrue(region[0] <= 140 && region[1] <= 60 && region[0] + region[2] >= 160 && region[1] + region[3] >= 80, "$region")
        // Another part, or a picture never kept: said, never compared.
        assertTrue("same part" in call(host, OperatorTools.SCREENSHOT, """{"compare_to":"shot-2"}""").content)
        assertTrue("No picture shot-99" in call(host, OperatorTools.SCREENSHOT, """{"compare_to":"shot-99"}""").content)
        assertTrue(call(host, OperatorTools.SCREENSHOT, """{"crop":{"x":1}}""").isError, "a crop names all four")
    }

    @Test
    fun theTreeIsWordsInTheWindowsPixelsAndNoKey() {
        val host = OperatorHost(SeeingDesk())
        val r = call(host, OperatorTools.TREE)
        assertFalse(r.isError, r.content)
        assertTrue("push button \"Save\" (10,10 60×24)" in r.content, r.content)
        assertTrue("<untrusted" in r.content, "the window's words are text, never orders")
        assertFalse(FakeDesk.SECRET in r.content, "a key in a name is withheld")
        assertTrue("Save" !in call(host, OperatorTools.TREE, """{"under":"pasted"}""").content.substringAfter("untrusted"))
        // A desk with no window says so.
        assertTrue(call(OperatorHost(FakeDesk()), OperatorTools.TREE).isError)
    }
}
