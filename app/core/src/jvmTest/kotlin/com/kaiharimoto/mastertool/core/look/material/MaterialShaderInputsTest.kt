package com.kaiharimoto.mastertool.core.look.material

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.double
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * What the shader is handed (MATERIAL.md §4.3) is `material.js`'s `shaderInputs()`: at seven steps of every golden case, every
 * uniform exactly and each image's bytes by their hash (`docs/neue-ui/material/golden/shader-inputs.json`, written by
 * `tools/neue-ui-material/shader-golden.js`). And the shader path's own step (`stepForShader`, no per-pixel work) hands it
 * the same as a CPU step at the same moment.
 */
class MaterialShaderInputsTest {
    private val golden = File("../../docs/neue-ui/material/golden")

    @Test
    fun everyInputIsMaterialJsAtEveryCheckedStep() {
        val cases = Json.parseToJsonElement(File(golden, "cases.json").readText()).jsonObject["cases"]!!.jsonArray.map { it.jsonObject }
        val items = Json.parseToJsonElement(File(golden, "shader-inputs.json").readText()).jsonObject["items"]!!.jsonArray.map { it.jsonObject }
        var checked = 0
        for (case in cases) {
            val name = case["name"]!!.jsonPrimitive.content
            val want = items.filter { it["case"]!!.jsonPrimitive.content == name }.associateBy { it["step"]!!.jsonPrimitive.int }
            val holds = case["hold"]?.jsonArray?.map { r -> val o = r.jsonObject; MaterialTile.Hold(o["x"]!!.jsonPrimitive.double, o["y"]!!.jsonPrimitive.double, o["w"]!!.jsonPrimitive.double, o["h"]!!.jsonPrimitive.double) } ?: emptyList()
            val recede = case["recede"]?.jsonPrimitive?.booleanOrNull ?: false
            fun tile() = MaterialTile(case["W"]!!.jsonPrimitive.double, case["H"]!!.jsonPrimitive.double, case["k"]!!.jsonPrimitive.double, holds = holds, recede = recede)
            // The CPU path, as the goldens were made, and the shader path's own step beside it.
            val cpu = tile()
            val gpu = tile()
            fun check(step: Int) {
                val w = want[step] ?: return
                val got = MaterialShaderInputs.of(cpu)
                val uniforms = w["uniforms"]!!.jsonObject
                assertEquals(uniforms.keys, got.uniforms.keys, "$name step $step: the uniforms' names")
                for ((k, v) in uniforms) {
                    val expect = if (v is JsonArray) v.map { it.jsonPrimitive.double } else listOf(v.jsonPrimitive.double)
                    assertEquals(expect, got.uniforms[k]!!.toList(), "$name step $step: $k")
                }
                for ((label, img) in listOf("field" to got.field, "lut" to got.lut, "hash" to got.hash)) {
                    val arr = w[label]!!.jsonArray
                    assertEquals(listOf(arr[0].jsonPrimitive.int, arr[1].jsonPrimitive.int), listOf(img.w, img.h), "$name step $step: the $label's size")
                    assertEquals(arr[2].jsonPrimitive.content, MaterialTables.fnv(img.bytes), "$name step $step: the $label's bytes")
                }
                // The shader path's step reaches the same inputs without the nodes, rows or specks.
                val viaShader = MaterialShaderInputs.of(gpu)
                for ((k, v) in got.uniforms) assertEquals(v.toList(), viaShader.uniforms[k]!!.toList(), "$name step $step: $k on the shader path")
                assertEquals(MaterialTables.fnv(got.field.bytes), MaterialTables.fnv(viaShader.field.bytes), "$name step $step: the field on the shader path")
                assertEquals(MaterialTables.fnv(got.hash.bytes), MaterialTables.fnv(viaShader.hash.bytes), "$name step $step: the hash on the shader path")
                checked++
            }
            cpu.step(0.0, 0.0)
            gpu.stepForShader(0.0, 0.0)
            check(0)
            for ((i, e) in case["inputs"]!!.jsonArray.map { it.jsonObject }.withIndex()) {
                val now = e["now"]!!.jsonPrimitive.double
                for (t in listOf(cpu, gpu)) {
                    e["ptr"]?.takeIf { it is JsonObject }?.jsonObject?.let { p ->
                        t.pointer(p["x"]!!.jsonPrimitive.double, p["y"]!!.jsonPrimitive.double, p["inside"]!!.jsonPrimitive.boolean, p["nx"]!!.jsonPrimitive.double, p["ny"]!!.jsonPrimitive.double, now)
                    }
                    if (e["leave"]?.jsonPrimitive?.booleanOrNull == true) t.leave()
                    t.ease(1.0 / MaterialTables.STEPS, now)
                }
                cpu.step(e["dt"]!!.jsonPrimitive.double, now)
                gpu.stepForShader(e["dt"]!!.jsonPrimitive.double, now)
                check(i + 1)
            }
        }
        assertTrue(checked == items.size, "checked $checked of ${items.size} golden steps")
    }
}
