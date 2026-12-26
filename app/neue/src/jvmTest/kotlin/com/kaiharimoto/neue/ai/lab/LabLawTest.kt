package com.kaiharimoto.neue.ai.lab

import com.kaiharimoto.mastertool.core.ai.AiSettings
import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.operator.OperatorPatch
import com.kaiharimoto.mastertool.core.operator.OperatorReach
import com.kaiharimoto.mastertool.core.sync.InboundPath
import com.kaiharimoto.mastertool.core.sync.SyncedPrefs
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import java.io.File
import kotlin.test.Test
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * The harness lab's laws (`docs/harness/LAB.md` §2): a variant is read only inside a lab run — the shipped path never names one;
 * Ai can neither start, read nor grade a trial; kai's pick is kai's tap alone; the budget is kai's, refused to Claude at the
 * desk; and the lab's folder never travels.
 */
class LabLawTest {
    private val roots = listOf(File("src"), File("../core/src"), File("../table/src"), File("../builder/src"))

    /** Shipped sources: every source set but the tests'. */
    private fun sources(): Sequence<File> = roots.asSequence().flatMap { it.walkTopDown() }
        .filter { it.isFile && it.extension == "kt" }
        .filter { f -> f.invariantSeparatorsPath.split('/').none { it.endsWith("Test") } }

    /**
     * Files of the lab itself, and the few that hold it: the holder's line, Settings' host and page (the lab's section, the
     * desk's alone), and the operator's door (`OperatorLab*`, after checkpoint 2).
     */
    private fun allowed(f: File): Boolean {
        val p = f.invariantSeparatorsPath
        // DialogsHaveRoomTest writes a made-up trial, to look at the lab's dialogs.
        return "/ai/lab/" in p || f.name in setOf("NeueHolders.kt", "NeueApp.kt", "SettingsPage.kt", "DialogsHaveRoomTest.kt") || f.name.startsWith("OperatorLab")
    }

    @Test
    fun theBudgetIsChangedFromSettingsAlone() {
        val callers = sources().filter { f -> f.name != "LabSettings.kt" && f.name != "Labs.kt" && Regex("""\.setBudget\(""").containsMatchIn(f.readText()) }.map { it.path }.toList()
        assertTrue(callers.isEmpty(), "the lab's budget changed from elsewhere: $callers")
    }

    @Test
    fun theShippedPathNeverNamesAVariantOrTheLab() {
        val names = Regex("""\b(HarnessVariant|LabPrompt|LabTools|LabBook|LabRun|LabHost|LabHistory|LabVerify|LabFacts|Labs)\b|\bh\.lab\b|\bholders\.lab\b""")
        val found = sources().filter { !allowed(it) && names.containsMatchIn(it.readText()) }.map { it.path }.toList()
        assertTrue(found.isEmpty(), "the lab named outside the lab: $found")
    }

    @Test
    fun onlyTheLabEditsALoopsHistory() {
        val found = sources().filter { f -> f.name != "AgentLoop.kt" && !allowed(f) && Regex("""\bshorten\s*=""").containsMatchIn(f.readText()) }.map { it.path }.toList()
        assertTrue(found.isEmpty(), "a loop's history edited outside the lab: $found")
    }

    @Test
    fun aiCanNeitherStartReadNorGradeATrial() {
        assertTrue(AiTools.all.none { "lab" in it.name.split('_') || "trial" in it.name }, "no tool of Ai's reaches the lab")
        assertTrue(DeskAction.entries.none { a -> a.name.split('_').any { it == "LAB" || it == "LABS" || it == "TRIAL" } }, "no action Ai's run_action could run")
        assertTrue("lab" in AiSettings.INTERNAL, "the lab's budget is no setting Ai changes")
        // Ai's own readers are rooted in Ai's folder and the World's; the lab is beside them, never under either.
        assertTrue(File("src").walkTopDown().filter { it.isFile && it.extension == "kt" && "/ai/lab/" !in it.invariantSeparatorsPath }
            .none { Regex(""""ai/lab|LabPaths""").containsMatchIn(it.readText()) && !allowed(it) })
    }

    @Test
    fun aTrialsChapterReachesTheGuideByKaisTapAlone() {
        // The one way a trial's words reach the deck's real guide: kai's "Add to my guide", never Claude's, never Ai's.
        val callers = sources().filter { f -> !f.name.startsWith("LabPick") && f.name != "Labs.kt" && Regex("""\.(keepDraft|undoDraft)\(""").containsMatchIn(f.readText()) }.map { it.path }.toList()
        assertTrue(callers.isEmpty(), "a trial's chapter added to the guide from elsewhere: $callers")
    }

    @Test
    fun kaisPickIsKaisTapAlone() {
        val callers = sources().filter { f -> !f.name.startsWith("LabPick") && f.name != "Labs.kt" && Regex("""\.pick\(\s*trial""").containsMatchIn(f.readText()) }.map { it.path }.toList()
        assertTrue(callers.isEmpty(), "kai's pick written from elsewhere: $callers")
    }

    @Test
    fun theBudgetIsKaisAndTheFolderNeverTravels() {
        assertTrue("lab" in SyncedPrefs.DEVICE)
        assertTrue("lab" in OperatorReach.REFUSED_PREFS)
        assertNotNull(OperatorPatch.refusal(Json.parseToJsonElement("""{"lab":{"dayTokens":999999999}}""").jsonObject), "Claude at the desk cannot raise it")
        assertNotNull(OperatorPatch.refusal(Json.parseToJsonElement("""{"lab":{"dayTokens":1}}""").jsonObject), "nor change it at all")
        // kai's $20 in all and kai's yes (2026-12-08): never raised or switched on from the desk.
        assertNotNull(OperatorPatch.refusal(Json.parseToJsonElement("""{"lab":{"totalCents":100000}}""").jsonObject), "kai's total is kai's")
        assertNotNull(OperatorPatch.refusal(Json.parseToJsonElement("""{"lab":{"allowed":true}}""").jsonObject), "kai's yes is kai's")
        assertTrue("lab" in InboundPath.DEVICE_FOLDERS)
        assertNull(InboundPath.safe("lab/trials/t/runs/00-baseline/book.json"), "never brought in by sync")
        assertNull(InboundPath.restorable("lab/variants/v.json"), "never restored from a backup")
    }
}
