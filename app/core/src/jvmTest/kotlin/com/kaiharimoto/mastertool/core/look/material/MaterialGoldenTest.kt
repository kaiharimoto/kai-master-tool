package com.kaiharimoto.mastertool.core.look.material

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.double
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import java.awt.image.BufferedImage
import java.io.File
import javax.imageio.ImageIO
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.fail

/**
 * Material's port draws `material.js`'s pixels (MATERIAL.md §9): the tables' hashes, kai's colour table, then every golden
 * case step by step, in that order, stopping at the first mismatch with the port's tile written beside the golden PNG under
 * `build/material/`. The goldens are `docs/neue-ui/material/golden/`, written by `tools/neue-ui-material/golden.js`, which
 * refuses to write unless `material.js` draws round five's page word for word.
 */
class MaterialGoldenTest {
    private val golden = File("../../docs/neue-ui/material/golden")
    private val index: JsonObject by lazy { Json.parseToJsonElement(File(golden, "cases.json").readText()).jsonObject }

    @Test
    fun theTablesAreMaterialJsTables() {
        val tables = index["tables"]!!.jsonObject
        assertEquals(tables["enc"]!!.jsonPrimitive.content, MaterialTables.fnv(ByteArray(4096) { MaterialTables.ENC[it].toByte() }), "the encoding table")
        assertEquals(tables["perm"]!!.jsonPrimitive.content, MaterialTables.fnv(ByteArray(512) { MaterialTables.PERM[it].toByte() }), "the noise's permutation")
    }

    @Test
    fun theColourTableIsKais() {
        val lut = index["lut"]!!.jsonObject
        val g = MaterialTile(640.0, 360.0, 1.0)
        val d = MaterialTile(640.0, 360.0, 1.0, recede = true)
        if (MaterialTables.fnv(g.lut) != lut["hash"]!!.jsonPrimitive.content || MaterialTables.fnv(d.lut) != lut["recedeHash"]!!.jsonPrimitive.content) {
            val table = Json.parseToJsonElement(File(golden, "lut.json").readText()).jsonObject
            for ((name, port) in listOf("lut" to g.lut, "recede" to d.lut)) {
                val want = table[name]!!.jsonArray
                for (i in port.indices) {
                    val w = want[i].jsonPrimitive.long.toInt()
                    if (w != port[i]) fail("the colour table ($name) differs first at $i (mix ${i / 160}, lightness ${i % 160}): ${hex(port[i])}, not ${hex(w)}")
                }
            }
            fail("the colour table's hash differs, but no entry does")
        }
    }

    @Test
    fun everyGoldenCaseStepByStep() {
        for (case in index["cases"]!!.jsonArray.map { it.jsonObject }) replay(case, live = false)
    }

    /**
     * A menu held and a dialog open as the app gives them, after the tile is built (`setHolds`, `setRecede`; MATERIAL.md §10):
     * the same hashes as a tile built with them, which are the page's.
     */
    @Test
    fun aHoldAndARecedeGivenLiveDrawAsTheGoldens() {
        val live = index["cases"]!!.jsonArray.map { it.jsonObject }.filter { it["hold"] != null || it["recede"]?.jsonPrimitive?.booleanOrNull == true }
        assertEquals(2, live.size, "the golden cases with a menu held and a dialog open")
        for (case in live) replay(case, live = true)
    }

    private fun replay(case: JsonObject, live: Boolean) {
        run {
            val name = case["name"]!!.jsonPrimitive.content + if (live) "-live" else ""
            val holds = case["hold"]?.jsonArray?.map { r ->
                val o = r.jsonObject
                MaterialTile.Hold(o["x"]!!.jsonPrimitive.double, o["y"]!!.jsonPrimitive.double, o["w"]!!.jsonPrimitive.double, o["h"]!!.jsonPrimitive.double)
            } ?: emptyList()
            val recede = case["recede"]?.jsonPrimitive?.booleanOrNull ?: false
            val g = if (!live) {
                MaterialTile(case["W"]!!.jsonPrimitive.double, case["H"]!!.jsonPrimitive.double, case["k"]!!.jsonPrimitive.double, holds = holds, recede = recede)
            } else {
                MaterialTile(case["W"]!!.jsonPrimitive.double, case["H"]!!.jsonPrimitive.double, case["k"]!!.jsonPrimitive.double).also {
                    it.setHolds(holds)
                    it.setRecede(recede)
                }
            }
            val tile = case["tile"]!!.jsonArray
            assertEquals(tile[0].jsonPrimitive.int to tile[1].jsonPrimitive.int, g.cols to g.rows, "$name: the tile's size")
            assertEquals(case["pp"]!!.jsonPrimitive.int, g.pp, "$name: the tile's pixel")
            assertEquals(case["sh"]!!.jsonPrimitive.int, g.sh, "$name: the nodes' spacing")
            val hashes = case["hashes"]!!.jsonArray.map { it.jsonPrimitive.content }
            check(name, 0, hashes[0], g.step(0.0, 0.0), g)
            for ((i, e) in case["inputs"]!!.jsonArray.map { it.jsonObject }.withIndex()) {
                val now = e["now"]!!.jsonPrimitive.double
                e["ptr"]?.takeIf { it is JsonObject }?.jsonObject?.let { p ->
                    g.pointer(p["x"]!!.jsonPrimitive.double, p["y"]!!.jsonPrimitive.double, p["inside"]!!.jsonPrimitive.boolean, p["nx"]!!.jsonPrimitive.double, p["ny"]!!.jsonPrimitive.double, now)
                }
                if (e["leave"]?.jsonPrimitive?.booleanOrNull == true) g.leave()
                g.ease(1.0 / MaterialTables.STEPS, now)
                check(name, i + 1, hashes[i + 1], g.step(e["dt"]!!.jsonPrimitive.double, now), g)
            }
        }
    }

    private fun check(name: String, step: Int, want: String, tile: IntArray, g: MaterialTile) {
        val got = MaterialTables.fnv(tile)
        if (got == want) return
        val out = File("build/material").apply { mkdirs() }
        val img = BufferedImage(g.cols, g.rows, BufferedImage.TYPE_INT_RGB)
        for (y in 0 until g.rows) for (x in 0 until g.cols) {
            val v = tile[y * g.cols + x]
            img.setRGB(x, y, ((v and 255) shl 16) or (v and 0xff00) or ((v ushr 16) and 255))
        }
        ImageIO.write(img, "png", File(out, "$name-step$step.png"))
        fail("$name: step $step's tile is $got, not $want (the port's tile is build/material/$name-step$step.png; the golden's final tile is docs/neue-ui/material/golden/$name.png)")
    }

    private fun hex(v: Int) = (v.toLong() and 0xFFFFFFFFL).toString(16).padStart(8, '0')
}
