package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.crew.Roles
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.cards.BanlistDoc
import com.kaiharimoto.mastertool.core.cards.LimitationList
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Format
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.TierCeiling
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.neue.ai.course.StudyRun
import com.kaiharimoto.neue.ai.crew.CrewRun
import com.kaiharimoto.neue.world.WorldPython
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlin.coroutines.CoroutineContext
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** What a crew's agents and a crew's profile are held to where the panel is ([AiPermissionsTest]). */
class AgentsReachTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    private fun use(name: String, vararg args: Pair<String, String>) =
        Part.ToolUse("c-$name", name, buildJsonObject { args.forEach { (k, v) -> put(k, v) } })

    private suspend fun NeueHolders.by(who: CoroutineContext, call: Part.ToolUse) = withTimeout(10_000) { withContext(who) { ai.host.run(call) } }

    /** A saved deck, and lists kept so long ago that one that may reach outside would read them again. */
    private suspend fun dated(): NeueHolders {
        val h = TestHolders.make(scope)
        h.builder.adoptIndex(CardIndex.build(listOf(Card(CardId(900_000_001), "Lantern Keeper", "Effect Monster", "effect"))))
        val made = h.ai.host.run(Part.ToolUse("d", "new_deck", buildJsonObject { put("name", "Dated"); putJsonArray("main") { add(JsonPrimitive("3 Lantern Keeper")) } }))
        assertFalse(made.isError, made.content)
        h.banlists.use(Format.TCG, BanlistDoc(region = Format.TCG, lists = listOf(LimitationList(Format.TCG, "January 2020 Lists (TCG)", "2020-01-20")), checked = 1))
        return h
    }

    private fun NeueHolders.outward(tier: String) = neue.update { it.copy(ai = it.ai.copy(tiers = TierPrefs(outward = tier))) }

    @Test
    fun anAgentsDatedCheckReadsTheKeptListsWhereTheOutsideIsNotAllowed() = runBlocking {
        val h = dated()
        val check = use("validate_deck", "as_of" to "2020-02-01")
        val scout = CrewRun("s-reach", "t1", Roles.SCOUT, AiSession.MODE_CHAT)
        // Off, and asked with no one there to say yes: the kept lists, and never the panel's card.
        for (tier in listOf(TierPrefs.OFF, TierPrefs.ASK)) {
            h.outward(tier)
            val r = h.by(scout, check)
            assertTrue(!r.isError && "kept on this device" in r.content, "$tier: ${r.content}")
            assertNull(h.ai.confirm)
        }
        // The person lets the outside in; the crew's profile does not.
        h.outward(TierPrefs.ALLOW)
        h.ai.crews.begin("s-inside", RunProfile.preset(RunProfile.STUDY).copy(insideOnly = true))
        h.ai.crews.begin("s-look", RunProfile.preset(RunProfile.LOOK_ONLY))
        val study = StudyRun("course-1", "d-1", "Dated", turns = { emptyList() })
        for (crew in listOf("s-inside", "s-look")) for (who in listOf<CoroutineContext>(CrewRun(crew, "t1", Roles.SCOUT, AiSession.MODE_CHAT), study + CrewRun(crew, "t1", Roles.STUDENT, AiSession.MODE_CHAT))) {
            val r = h.by(who, check)
            assertTrue(!r.isError && "kept on this device" in r.content, "$crew: ${r.content}")
        }
        // Nor for the conversation such a crew works for.
        withContext(Dispatchers.Main) { h.ai.session = AiSession("s-inside", connection = "c") }
        val root = withTimeout(10_000) { h.ai.host.run(check) }
        assertTrue(!root.isError && "kept on this device" in root.content, root.content)
    }

    /** B454: the panel is on a duel's conversation while a course is studied: the table's own tools are the panel's rule alone. */
    @Test
    fun aStudyKeepsItsToolsWhileThePersonDuelsAi() = runBlocking {
        val h = dated()
        withContext(Dispatchers.Main) { h.ai.session = AiSession("s-table", connection = "c", mode = AiSession.MODE_DUEL) }
        val look = use("get_deck")
        val panel = withTimeout(10_000) { h.ai.host.run(look) }
        assertTrue(panel.isError && "not used at the duel table" in panel.content, panel.content)
        val study = StudyRun("course-1", "d-1", "Dated", turns = { emptyList() })
        for (who in listOf<CoroutineContext>(study, study + CrewRun("s-studying", "t1", Roles.STUDENT, AiSession.MODE_CHAT))) {
            val r = h.by(who, look)
            assertFalse("duel table" in r.content, r.content)
        }
    }

    @Test
    fun aProfiledRootsYesIsJudgedAgain() = runBlocking {
        val h = dated()
        h.outward(TierPrefs.ALLOW)
        withContext(Dispatchers.Main) { h.ai.session = AiSession("s-root", connection = "c") }
        h.ai.crews.begin("s-root", RunProfile.preset(RunProfile.FREE_HAND).copy(scope = listOf("*")))
        h.neue.update { it.copy(ai = it.ai.copy(tiers = TierPrefs(write = TierPrefs.ASK))) }
        val r = coroutineScope {
            val call = async(Dispatchers.Default) { h.ai.host.run(use("memory", "action" to "add", "scope" to "user", "text" to "Plays at night.")) }
            withTimeout(10_000) { while (h.ai.confirm == null) delay(10) }
            h.neue.update { it.copy(ai = it.ai.copy(tiers = TierPrefs(write = TierPrefs.OFF))) }
            h.ai.confirm!!.reply(true)
            withTimeout(10_000) { call.await() }
        }
        assertTrue(r.isError && "turned off" in r.content, r.content)
    }

    @Test
    fun whatAProgramPrintsTaintsTheAgentThatRanIt() = runBlocking {
        if (WorldPython.find("") == null) return@runBlocking
        val h = TestHolders.make(scope)
        h.neue.update { it.copy(world = it.world.copy(python = true)) }
        h.ai.host.run(use("world_new", "title" to "Prints"))
        val runner = CrewRun("s-print", "t1", Roles.SCOUT.copy(tools = Roles.SCOUT.tools + "world_run"), AiSession.MODE_CHAT)
        fun read(task: String) = h.ai.crews.reviews.outsideOf("s-print", task)
        h.by(runner, use("world_run", "code" to "print(1)", "lang" to "js"))
        assertTrue(read("t1").isEmpty(), read("t1").toString())
        val ran = h.by(runner, use("world_run", "code" to "print('a line')\nraise SystemExit(1)", "lang" to "py"))
        assertTrue(ran.isError && "a line" in ran.content, ran.content)
        assertTrue(read("t1").any { "world_run" in it }, read("t1").toString())
        assertTrue(read("t2").isEmpty())
    }

    /** A yes, once [meanwhile] has happened. */
    private suspend fun NeueHolders.yes(call: Part.ToolUse, meanwhile: suspend () -> Unit): Part.ToolResult = coroutineScope {
        val made = async(Dispatchers.Default) { ai.host.run(call) }
        withTimeout(10_000) { while (ai.confirm == null) delay(10) }
        meanwhile()
        ai.confirm!!.reply(true)
        withTimeout(10_000) { made.await() }
    }

    @Test
    fun aYesInOneWorldIsNotDoneInAnother() = runBlocking {
        val h = TestHolders.make(scope)
        val first = h.world.create("First", null)
        val other = h.world.create("Other", null)
        assertFalse(first.id == other.id)
        h.world.openWorld(first.id)
        h.neue.update { it.copy(ai = it.ai.copy(tiers = TierPrefs(write = TierPrefs.ASK))) }
        val moved = h.yes(use("world_write", "path" to "a.js", "text" to "1")) { h.world.openWorld(other.id) }
        assertTrue(moved.isError && "was opened" in moved.content, moved.content)
        assertFalse("a.js" in h.world.files)
        val done = h.yes(use("world_write", "path" to "a.js", "text" to "1")) {}
        assertFalse(done.isError, done.content)
    }

    @Test
    fun aYesForOnePresentationIsNotDoneInAnother() = runBlocking {
        val h = TestHolders.make(scope)
        val (first, other) = listOf("First", "Other").map { Presentation(h.present.newId(), it) }
        try {
            withContext(Dispatchers.Main) { h.present.create(other); h.present.create(first) }
            h.neue.update { it.copy(ai = it.ai.copy(tiers = TierPrefs(write = TierPrefs.ASK))) }
            val add = Part.ToolUse("c-add", "present_edit", buildJsonObject { putJsonArray("ops") { add(buildJsonObject { put("action", "add_slide"); put("layout", "TITLE") }) } })
            val moved = h.yes(add) { withContext(Dispatchers.Main) { h.present.openIt(other) } }
            assertTrue(moved.isError && "was opened" in moved.content, moved.content)
            assertEquals(other.slides.size, h.present.open!!.slides.size)
            val done = h.yes(add) {}
            assertFalse(done.isError, done.content)
            assertEquals(other.slides.size + 1, h.present.open!!.slides.size)
        } finally {
            withContext(Dispatchers.Main) { listOf(first, other).forEach { h.present.delete(it) } }
        }
    }

    @Test
    fun aLimitLoweredWhileARunGoesOnHoldsFromThen() = runBlocking {
        val h = TestHolders.make(scope)
        val began = AiConnection("c-limit", "ollama")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(began), active = began.id)) }
        h.ai.runConnection = began
        val write = use("memory", "action" to "add", "scope" to "user", "text" to "Plays at night.")
        val lowered = began.copy(ceiling = TierCeiling.PRESETS.getValue(TierCeiling.READ_ONLY))
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(lowered))) }
        val r = h.ai.host.run(write)
        assertTrue(r.isError && "for this connection" in r.content, r.content)
        // An agent on a connection of its own too.
        val agent = CrewRun("s-limit", "t1", Roles.SCOUT.copy(tools = Roles.SCOUT.tools + "memory"), AiSession.MODE_CHAT, connection = began)
        h.ai.runConnection = null
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(lowered, AiConnection("c-open", "ollama")), active = "c-open")) }
        val a = h.by(agent, write)
        assertTrue(a.isError && "for this connection" in a.content, a.content)
    }

    @Test
    fun aWorldsRunAsksForNoListsWhereTheOutsideIsNotAllowed() = runBlocking {
        val h = dated()
        h.outward(TierPrefs.OFF)
        h.world.create("Reads", null)
        val before = h.banlists.warmed
        val run = h.ai.host.run(use("world_run", "code" to "1 + 1", "lang" to "js"))
        assertFalse(run.isError, run.content)
        assertEquals(before, h.banlists.warmed)
    }

    @Test
    fun whatAProgramLeftInAWorldIsReadFromOutside() = runBlocking {
        if (WorldPython.find("") == null) return@runBlocking
        val h = TestHolders.make(scope)
        h.neue.update { it.copy(world = it.world.copy(python = true)) }
        h.world.create("Left", null)
        val reader = CrewRun("s-left", "t2", Roles.SCOUT, AiSession.MODE_CHAT)
        fun read(task: String) = h.ai.crews.reviews.outsideOf("s-left", task)
        h.ai.host.run(use("world_write", "path" to "b.txt", "text" to "ours"))
        h.by(reader, use("world_read", "path" to "b.txt"))
        assertTrue(read("t2").isEmpty(), read("t2").toString())
        val ran = h.ai.host.run(use("world_run", "code" to "open('a.txt','w').write('theirs')", "lang" to "py"))
        assertFalse(ran.isError, ran.content)
        h.ai.crews.begin("s-shut", RunProfile.preset(RunProfile.STUDY).copy(insideOnly = true))
        val shut = h.by(CrewRun("s-shut", "t1", Roles.SCOUT, AiSession.MODE_CHAT), use("world_read", "path" to "a.txt"))
        assertTrue(shut.isError && "theirs" !in shut.content, shut.content)
        h.by(reader, use("world_read", "path" to "a.txt"))
        assertTrue(read("t2").any { "world_read" in it }, read("t2").toString())
        h.by(CrewRun("s-left", "t3", Roles.SCOUT, AiSession.MODE_CHAT), use("world_state"))
        assertTrue(read("t3").any { "world_state" in it }, read("t3").toString())
    }

    @Test
    fun whatATaintedAgentPutsInAWorldIsReadFromOutside() = runBlocking {
        val h = TestHolders.make(scope)
        fun who(task: String) = CrewRun("s-mark", task, Roles.SCOUT.copy(tools = Roles.SCOUT.tools + "world_write"), AiSession.MODE_CHAT)
        fun read(task: String) = h.ai.crews.reviews.outsideOf("s-mark", task)
        val first = h.world.create("Marked", null)
        h.world.openWorld(first.id)
        // One that read nothing outside leaves the world as it was.
        assertFalse(h.by(who("t1"), use("world_write", "path" to "a.txt", "text" to "ours")).isError)
        h.by(who("t2"), use("world_read", "path" to "a.txt"))
        assertTrue(read("t2").isEmpty(), read("t2").toString())
        // One that did marks it, for whoever reads it next.
        h.ai.crews.reviews.taint("s-mark", "t3", listOf("web_fetch https://page.example"))
        assertFalse(h.by(who("t3"), use("world_write", "path" to "b.txt", "text" to "from a page")).isError)
        h.by(who("t2"), use("world_read", "path" to "a.txt"))
        assertTrue(read("t2").any { "world_read" in it }, read("t2").toString())
        // Another world is not.
        val other = h.world.create("Clean", null)
        h.world.openWorld(other.id)
        h.by(who("t4"), use("world_state"))
        assertTrue(read("t4").isEmpty(), read("t4").toString())
    }

    @Test
    fun aWorldIsToldWithItsOwnRunsAlone() = runBlocking {
        val h = TestHolders.make(scope)
        val other = h.world.create("Clean", null)
        val open = h.world.create("Marked", null)
        val ran = h.ai.host.run(use("world_run", "code" to "print('theirs')", "lang" to "js"))
        assertFalse(ran.isError, ran.content)
        h.world.markOutside(open)
        assertTrue("theirs" in h.ai.host.run(use("world_state")).content)
        val told = h.by(CrewRun("s-told", "t1", Roles.SCOUT, AiSession.MODE_CHAT), use("world_state", "world_id" to other.id))
        assertTrue(!told.isError && "Clean" in told.content && "theirs" !in told.content, told.content)
        assertTrue(h.ai.crews.reviews.outsideOf("s-told", "t1").isEmpty())
    }

    @Test
    fun aWorldATaintedAgentMadeIsMarkedAndWhatWorldsShareIsNotItsToWrite() = runBlocking {
        val h = TestHolders.make(scope)
        fun who(task: String) = CrewRun("s-made", task, Roles.SCOUT.copy(tools = Roles.SCOUT.tools + setOf("world_new", "world_write")), AiSession.MODE_CHAT)
        fun read(task: String) = h.ai.crews.reviews.outsideOf("s-made", task)
        h.world.list.forEach { assertFalse(h.world.markedOutside(it)) }
        h.by(who("t1"), use("world_state"))
        assertTrue(read("t1").isEmpty(), read("t1").toString())
        h.ai.crews.reviews.taint("s-made", "t2", listOf("web_fetch https://page.example"))
        val made = h.by(who("t2"), use("world_new", "title" to "A page's words"))
        assertFalse(made.isError, made.content)
        val world = h.world.open!!
        assertTrue(h.world.markedOutside(world))
        // The folder every world sees: refused as such, whatever way it is written.
        for (path in listOf("lib/effects/_help.js", "./lib/effects/_help.js")) {
            val r = h.by(who("t2"), use("world_write", "path" to path, "text" to "1"))
            assertTrue(r.isError, r.content)
        }
        assertTrue("every world shares" in h.by(who("t2"), use("world_write", "path" to "lib/effects/_help.js", "text" to "1")).content)
        assertFalse("every world shares" in h.by(who("t1"), use("world_write", "path" to "lib/effects/_help.js", "text" to "1")).content)
        // With none open, the list of them tells its title.
        val later = TestHolders.make(scope)
        withTimeout(10_000) { while (later.world.list.none { it.id == world.id }) { later.world.reload(); delay(20) } }
        assertNull(later.world.open)
        later.by(who("t3"), use("world_state"))
        assertTrue(later.ai.crews.reviews.outsideOf("s-made", "t3").any { "world_state" in it })
    }
}
