package com.kaiharimoto.mastertool.core.operator

import com.kaiharimoto.mastertool.core.ai.AiSettings
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** desk_set_prefs's merge-patch and what the operator may never reach (`K.md` §2 law 5, §3). */
class OperatorPatchTest {
    private fun o(s: String) = Json.parseToJsonElement(s).jsonObject
    private val current = OperatorPatch.json.encodeToJsonElement(NeuePreferences.serializer(), NeuePreferences()).jsonObject

    private fun decoded(patch: String): Pair<NeuePreferences?, String?> {
        val r = OperatorPatch.apply(current, o(patch))
        r.refusal?.let { return null to it }
        val p = runCatching { OperatorPatch.json.decodeFromJsonElement(NeuePreferences.serializer(), r.merged!!) }.getOrElse { return null to "decode: ${it.message}" }
        val back = OperatorPatch.json.encodeToJsonElement(NeuePreferences.serializer(), p).jsonObject
        return OperatorPatch.unkept(o(patch), back)?.let { null to it } ?: (p to null)
    }

    @Test
    fun aPatchMergesAndOnlyWhatItNamesChanges() {
        val (p, why) = decoded("""{"theme":"INK","ai":{"factCheck":false},"scale":1}""")
        assertNull(why)
        assertEquals("INK", p!!.theme.name)
        assertEquals(false, p.ai.factCheck)
        assertEquals(NeuePreferences().ai.name, p.ai.name, "what it did not name stays")
        assertEquals(1f, p.scale, "a whole number for a decimal is the same value")
    }

    @Test
    fun aFieldTheSettingsDoNotHaveOrAWrongKindIsRefusedWhole() {
        assertTrue(decoded("""{"themee":"INK"}""").second!!.contains("themee"))
        assertTrue(decoded("""{"ai":{"factChek":false}}""").second!!.contains("ai.factChek"))
        assertNotNull(decoded("""{"scale":"big"}""").second)
    }

    @Test
    fun theOperatorCannotWidenItselfOnlyTurnItselfOff() {
        listOf(
            """{"operator":{"door":true}}""", """{"operator":{"onlyClaude":false}}""", """{"operator":{"port":8080}}""",
            """{"operator":{"on":true}}""", """{"operator":{"on":false,"door":true}}""", """{"operator":null}""",
            """{"operator":{}}""", """{"operator":{"keepRunning":"true"}}""", """{"operator":{"keepRunning":1}}""", """{"operator":{"keepRunning":null}}""",
            """{"operator":{"keepRunning":true,"door":true}}""", """{"operator":{"keepRunning":true,"on":true}}""", """{"operator":{"on":"false"}}""",
            """{"operator":{"hostname":"x.example"}}""",
        ).forEach { assertNotNull(OperatorPatch.refusal(o(it)), it) }
        assertNull(OperatorPatch.refusal(o("""{"operator":{"on":false}}""")))
        // Keep Neue running, either way, is kai's one exception (2026-12-08).
        assertNull(OperatorPatch.refusal(o("""{"operator":{"keepRunning":true}}""")))
        assertNull(OperatorPatch.refusal(o("""{"operator":{"keepRunning":false}}""")))
        assertNull(OperatorPatch.refusal(o("""{"operator":{"on":false,"keepRunning":false}}""")))
    }

    /** An allowlist: every switch the operator has, and any added later, is refused unless it is one of the two. */
    @Test
    fun everyOtherSwitchOfItsOwnIsRefusedWhateverItIsSetTo() {
        val all = OperatorPatch.json.encodeToJsonElement(OperatorPrefs.serializer(), OperatorPrefs()) as JsonObject
        assertTrue(all.keys.containsAll(OperatorPatch.OWN), "the allowlist names a switch the operator does not have")
        (all.keys - OperatorPatch.OWN).forEach { k ->
            assertNotNull(OperatorPatch.refusal(JsonObject(mapOf("operator" to JsonObject(mapOf(k to all.getValue(k)))))), k)
        }
        assertEquals(setOf("on", "keepRunning"), OperatorPatch.OWN)
    }

    @Test
    fun nothingThatRunsAProgramOrCodeChanges() {
        listOf(
            """{"world":{"python":true}}""", """{"world":{"pythonPath":"/tmp/x"}}""", """{"mapperTrain":{"on":true}}""",
            """{"ai":{"connections":[]}}""", """{"ai":{"courseBrowser":"/bin/sh"}}""",
        ).forEach { assertNotNull(OperatorPatch.refusal(o(it)), it) }
    }

    /** B1201: friends type the Lounge's passcode at its address. Ai cannot change it either: nothing of the Lounge is its setting. */
    @Test
    fun theLoungesAddressIsThePersonsAlone() {
        listOf("""{"lounge":{"address":"elsewhere.example"}}""", """{"lounge":{"address":null,"port":47000}}""", """{"lounge":null}""", """{"lounge":7}""")
            .forEach { assertTrue(OperatorPatch.refusal(o(it))!!.startsWith("lounge.address is the person's alone"), it) }
        assertNull(OperatorPatch.refusal(o("""{"lounge":{"port":47000}}""")))
        assertTrue("lounge" in AiSettings.INTERNAL)
    }

    @Test
    fun mergePatchIsRfc7396() {
        assertEquals(o("""{"a":{"b":2,"d":4},"e":5}"""), OperatorPatch.merge(o("""{"a":{"b":1,"c":3,"d":4}}"""), o("""{"a":{"b":2,"c":null},"e":5}""")))
    }

    @Test
    fun aWorldsPythonAndMapperTrainingAreRefused() {
        assertNotNull(OperatorReach.toolRefusal("world_run", o("""{"code":"print(1)","lang":"py"}""")))
        assertNotNull(OperatorReach.toolRefusal("world_run", o("""{"path":"sim.PY"}""")))
        listOf("sim.py/", " sim.py ", "./lab//sim.PY", "lab\\sim.py\\").forEach { p ->
            assertNotNull(OperatorReach.toolRefusal("world_run", JsonObject(mapOf("path" to JsonPrimitive(p)))), p)
        }
        assertNull(OperatorReach.toolRefusal("world_run", o("""{"path":"sim.js"}""")))
        assertNotNull(OperatorReach.toolRefusal("train_start", JsonObject(emptyMap())))
        assertNull(OperatorReach.toolRefusal("card_info", JsonObject(emptyMap())))
        assertNotNull(OperatorReach.actionRefusal(DeskAction.WORLD_RUN, worldFileIsPython = true))
        assertNull(OperatorReach.actionRefusal(DeskAction.WORLD_RUN, worldFileIsPython = false))
    }

    @Test
    fun aRunOnCodexIsRefusedClaudeCodeIsNot() {
        assertNotNull(OperatorReach.shellRefusal(listOf("anthropic", "codex"), "A crew"))
        assertNull(OperatorReach.shellRefusal(listOf("anthropic", "claude-code", "openai-compatible"), "A crew"))
    }

    @Test
    fun syncsAddressesAndAParentReplacedWholeAreRefused() {
        fun refused(p: String) = OperatorPatch.refusal(Json.parseToJsonElement(p).jsonObject)
        // Where SecretStore's WebDAV password and Drive's token are sent: an address, like ai.connections.
        listOf("""{"sync":{"webdavUrl":"https://x"}}""", """{"sync":{"webdavUser":"me"}}""", """{"sync":{"service":"webdav"}}""",
            """{"sync":{"folder":"/x"}}""", """{"sync":{"account":"a"}}""").forEach { assertNotNull(refused(it), it) }
        // A null (or any non-object) on a parent resets everything under it, the refused fields too.
        listOf("""{"ai":null}""", """{"sync":null}""", """{"ai":1}""", """{"sync":"off"}""").forEach { assertNotNull(refused(it), it) }
        // What may change.
        listOf("""{"sync":{"auto":false}}""", """{"sync":{"deviceName":"Desk"}}""", """{"ai":{"factCheck":false}}""").forEach { assertNull(refused(it), it) }
        val current = OperatorPatch.json.encodeToJsonElement(com.kaiharimoto.mastertool.core.prefs.NeuePreferences.serializer(),
            com.kaiharimoto.mastertool.core.prefs.NeuePreferences()).jsonObject
        val r = OperatorPatch.apply(current, Json.parseToJsonElement("""{"sync":{"auto":false}}""").jsonObject)
        assertNull(r.refusal)
        assertEquals("false", r.merged!!.jsonObject["sync"]!!.jsonObject["auto"].toString())
    }
}
