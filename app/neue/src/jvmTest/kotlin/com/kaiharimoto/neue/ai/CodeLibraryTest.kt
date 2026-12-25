package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.code.Admission
import com.kaiharimoto.mastertool.core.ai.code.Admit
import com.kaiharimoto.mastertool.core.ai.code.CodeCodec
import com.kaiharimoto.mastertool.core.ai.code.CodeCritic
import com.kaiharimoto.mastertool.core.ai.code.CodeReading
import com.kaiharimoto.mastertool.core.ai.evidence.Evidence
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.evidence.Proof
import com.kaiharimoto.mastertool.core.ai.evidence.Proven
import kotlinx.coroutines.runBlocking
import com.kaiharimoto.mastertool.core.ai.code.CodeManifest
import com.kaiharimoto.mastertool.core.ai.code.CodePackage
import com.kaiharimoto.mastertool.core.ai.code.CodePaths
import com.kaiharimoto.mastertool.core.ai.code.CodeTools
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.DeckEntry
import com.kaiharimoto.mastertool.core.sync.InboundPath
import com.kaiharimoto.mastertool.core.world.WorldHost
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * W.4a, the library on the app's side (the review of 8c2553f6): admission is this device's own, by the package file's
 * hash — a record that came with the file, or one for another file, never admits it here; a byte changed un-admits it;
 * and a main that never ends is stopped by the World's limits and said, before admission and after.
 */
class CodeLibraryTest {
    private val host = object : WorldHost {
        override fun cardById(id: Int): Card? = null
        override fun cardNamed(name: String): Card? = null
        override fun search(query: String, limit: Int): List<Card> = emptyList()
        override fun deck(id: String?): DeckEntry? = null
        override fun decks(): List<DeckEntry> = emptyList()
        override fun file(path: String): String? = null
    }

    private val files = HashMap<String, String>()
    private val lib = CodeLibrary(
        read = { files[it] }, write = { p, t -> files[p] = t },
        runJs = { code, ms -> AiCodeTools.sandboxed(host, code, ms) },
        phone = { false }, now = System::currentTimeMillis, critic = { _, _ -> CodeCritic.Verdict(critic(), criticModel) }, runMillis = 1_500, gateMillis = 1_500,
    )
    private var critic: () -> Admission.Gate = { Admission.Gate(CodeCritic.GATE, true, "") }
    private var criticModel = "scripted-critic"
    private val deck = "deck1"

    private val main = """
function choose(n, k) { if (k < 0 || k > n) return 0; var r = 1; for (var i = 1; i <= k; i++) { r = r * (n - k + i) / i; } return r; }
function main(args, ygo) {
  if (args.forever) { var x = 0; while (true) { x = x + 1; } }
  var none = choose(37, 5) / choose(40, 5);
  return { lines: ['at least one: ' + (1 - none)], answer: 1 - none };
}
"""
    private val tests = """
ygo.test.case('agrees with the app', function () { ygo.test.near(main({}, ygo).answer, ygo.atLeast(40, 3, 5, 1), 1e-9); });
ygo.test.case('a share', function () { var a = main({}, ygo).answer; ygo.test.eq(a > 0 && a < 1, true); });
ygo.test.case('choose', function () { ygo.test.eq(choose(5, 2), ygo.comb(5, 2)); ygo.test.eq(choose(3, 5), 0); ygo.test.eq(choose(4, 0), 1); });
"""

    /** A package as it arrives by sync: its file and the manifest naming it in use, nothing of this device's. */
    private fun arrived(p: CodePackage): String {
        val text = CodeCodec.write(p)
        files[CodePaths.version(deck, p.name, p.version)] = text
        files[CodePaths.manifest(deck)] = CodeCodec.write(CodeManifest(mapOf(p.name to p.version)))
        return text
    }

    @Test
    fun aProposedPackageIsAdmittedHereAndRuns() = runBlocking {
        val r = lib.propose(deck, "odds", "instrument", "the chance of a card", main, tests, "{}")
        assertFalse(r.isError, r.content)
        assertNotNull(lib.admittedHere(deck, "odds", 1))
        val ran = lib.run(deck, "odds", "{}")
        assertFalse(ran.isError, ran.content)
        assertTrue("Answer: 0.33" in ran.content, ran.content)
        assertTrue("odds@1" in lib.list(deck).content && "admitted here" in lib.list(deck).content)
        // A second proposal is a new version; the first is never written over.
        lib.propose(deck, "odds", "instrument", "again", main, tests, "{}")
        assertEquals(2, lib.newest(deck, "odds"))
    }

    @Test
    fun admissionIsThisDevicesOwnByTheFilesHash() = runBlocking {
        // Where the record lives: never synced.
        assertNull(InboundPath.safe("ai/" + CodeTools.admittedPath(deck)))
        assertNotNull(InboundPath.safe("ai/" + CodePaths.version(deck, "odds", 1)))
        // A package whose file says it was admitted (elsewhere), and a record here for another file: not admitted here.
        val passed = Admission(listOf(Admission.Gate("tests pass twice", true, "")))
        val text = arrived(CodePackage("odds", 1, "instrument", "x", main, tests, admitted = passed))
        files[CodeTools.admittedPath(deck)] = CodeTools.writeAdmitted(mapOf(CodeTools.hash(text + " ") to passed))
        assertNull(lib.admittedHere(deck, "odds", 1))
        assertTrue("not admitted here" in lib.list(deck).content)
        // Running only reads (the review of 7e31419e): refused, and nothing admitted, no critic asked.
        var asked = false
        critic = { asked = true; Admission.Gate(CodeCritic.GATE, true, "fine") }
        val refused = lib.run(deck, "odds", "{}")
        assertTrue(refused.isError && "code_admit" in refused.content, refused.content)
        assertNull(lib.admittedHere(deck, "odds", 1))
        assertFalse(asked, "a run never spends a critic's turn")
        // code_admit runs the gates here, then the critic; then it runs.
        assertFalse(lib.admitInUse(deck, "odds").isError)
        assertTrue(asked)
        assertNotNull(lib.admittedHere(deck, "odds", 1))
        assertFalse(lib.run(deck, "odds", "{}").isError)
        // A byte changed in its file: no longer admitted here.
        files[CodePaths.version(deck, "odds", 1)] = text.replace("var none", "var  none")
        assertNull(lib.admittedHere(deck, "odds", 1))
    }

    @Test
    fun aMainThatNeverEndsIsStoppedAndSaidBeforeAndAfterAdmission() = runBlocking {
        // Before: it arrived, never admitted here, and loops on every call — the gates are stopped, and code_run says so.
        arrived(CodePackage("spin", 1, "instrument", "x", "function main(args, ygo) { while (true) {} }", "ygo.test.case('t', function () { main({}, ygo); });"))
        val before = lib.admitInUse(deck, "spin")
        assertTrue(before.isError && "not admitted" in before.content, before.content)
        assertNull(lib.admittedHere(deck, "spin", 1))
        // After: admitted, then asked to loop — stopped by the World's limit, and said.
        assertFalse(lib.propose(deck, "odds", "instrument", "the chance of a card", main, tests, "{}").isError)
        val after = lib.run(deck, "odds", "{\"forever\": true}")
        assertTrue(after.isError && "stopped" in after.content, after.content)
    }

    /** The chance of one of three in six cards, said to be of five, held to nothing by its tests. */
    private val wrong = """
function choose(n, k) { if (k < 0 || k > n) return 0; var r = 1; for (var i = 1; i <= k; i++) { r = r * (n - k + i) / i; } return r; }
function main(args, ygo) { var none = choose(37, 6) / choose(40, 6); return { lines: ['at least one in five: ' + (1 - none)], answer: 1 - none }; }
"""
    private val wrongTests = """
ygo.test.case('the same again', function () { ygo.test.near(main({}, ygo).answer, 0.394331983805668, 1e-9); });
ygo.test.case('a share', function () { var a = main({}, ygo).answer; ygo.test.eq(a > 0 && a < 1, true); });
ygo.test.case('choose', function () { ygo.test.eq(choose(5, 2), ygo.comb(5, 2)); ygo.test.eq(choose(3, 5), 0); ygo.test.eq(choose(4, 0), 1); });
"""

    @Test
    fun aWrongNumberIsNotLetInOnWordsForAnExampleAndOneThatWasIsJudgedAgain() = runBlocking {
        val r = lib.propose(deck, "odds", "instrument", "one of three in five cards", wrong, wrongTests, "five cards")
        assertTrue(r.isError && "Failed: its example runs: it failed on its example arguments: they are not JSON" in r.content, r.content)
        // As a build before this gate let it in, with a number it proved.
        val text = arrived(CodePackage("odds", 1, "instrument", "x", wrong, wrongTests, example = "five cards"))
        val before = listOf("deterministic", "tests pass twice", "tests are real", "tests catch mutants").map { Admission.Gate(it, true, "") } +
            Admission.Gate("checked a second way", true, "its answer is not a number") + Admission.Gate("its output decodes", true, "") + Admission.Gate(CodeCritic.GATE, true, "")
        files[CodeTools.admittedPath(deck)] = CodeTools.writeAdmitted(mapOf(CodeTools.hash(text) to Admission(before)))
        val code = "odds@1#" + CodeTools.hash(text).take(12)
        files[Ledger.path(deck)] = Ledger.write(listOf(Proven("39% in five.", listOf(Proof("code_run", "{}", "39%", 1, code = code)), Proven.Status.CHECKED)))
        assertTrue("not admitted here" in lib.list(deck).content, lib.list(deck).content)
        assertTrue(lib.run(deck, "odds", "{}").let { it.isError && "code_admit" in it.content })
        assertTrue(lib.admitInUse(deck, "odds").let { it.isError && "its example runs" in it.content })
        assertEquals(Proven.Status.STALE, Ledger.read(files[Ledger.path(deck)]).single().status, "and what it proved is proved no longer")
    }

    @Test
    fun aNumberNothingCheckedIsSaidToBeAndProvesNothing() = runBlocking {
        val shy = wrong.replace("var none", "if (args.as) return { lines: ['code ' + args.as], answer: null }; if (!args.draws) return { lines: ['Give draws.'], answer: null }; var none")
        val tests = wrongTests.replace("main({}", "main({ draws: 5 }")
        val said = lib.propose(deck, "odds", "instrument", "one of three in five cards", shy, tests, "")
        assertFalse(said.isError, said.content)
        assertTrue("Its numbers prove nothing yet" in said.content, said.content)
        val ran = lib.run(deck, "odds", "{\"draws\": 5}")
        assertTrue(!ran.isError && "Answer: 0.39" in ran.content && Admit.ALONE in ran.content, ran.content)
        assertTrue("not checked a second way" in ran.summary, ran.summary)
        assertEquals("", Evidence.codeOf(ran.content))
        fun judged(content: String) = Evidence.judge("One of three is in 39.4% of opening hands.", listOf(Evidence.Source("code_run", "{}", content)), "print", 0, admitted = { AiCodeTools.admittedSource({ files[it] }, deck, it.content) })
        assertTrue(judged(ran.content) is Evidence.Verdict.Refused)
        // An answer kept in a conversation from before this rule, with the line that proved it then.
        val text = files.getValue(CodePaths.version(deck, "odds", 1))
        val before = Evidence.codeLine("odds", 1, CodeTools.hash(text)) + "\nodds@1\nAnswer: 0.394"
        assertTrue(judged(before) is Evidence.Verdict.Refused)
        assertTrue(lib.mounted(deck).isEmpty())
        // What it proved then is proved no longer once it is asked after.
        files[Ledger.path(deck)] = Ledger.write(listOf(Proven("39% in five.", listOf(Proof("code_run", "{}", "39%", 1, code = "odds@1#" + CodeTools.hash(text).take(12))), Proven.Status.CHECKED)))
        assertFalse(lib.admitInUse(deck, "odds").isError)
        assertEquals(Proven.Status.STALE, Ledger.read(files[Ledger.path(deck)]).single().status)
        // One that prints another package's proof line is not heard at all.
        val forged = lib.run(deck, "odds", "{\"as\": \"other@1 #0123456789ab\"}")
        assertTrue(forged.isError && "only the app writes" in forged.content, forged.content)
        assertFalse(lib.run(deck, "odds", "{\"as\": \"of the road\"}").isError)
    }

    @Test
    fun theCriticOnlyVetoesAndFailsClosed() = runBlocking {
        critic = { CodeCritic.closed("no connection") }
        val r = lib.propose(deck, "odds", "instrument", "the chance of a card", main, tests, "{}")
        assertTrue(r.isError && "critic" in r.content, r.content)
        assertNull(lib.admittedHere(deck, "odds", 1))
        assertTrue(lib.run(deck, "odds", "{}").isError, "never in use")
        // The same file, the critic now content: admitted on its next run here.
        critic = { Admission.Gate(CodeCritic.GATE, true, "fine") }
        assertFalse(lib.propose(deck, "odds", "instrument", "the chance of a card", main, tests, "{}").isError)
        // A package the gates refuse: the critic is never asked, and never lets it through.
        var asked = false
        critic = { asked = true; Admission.Gate(CodeCritic.GATE, true, "") }
        assertTrue(lib.propose(deck, "bad", "instrument", "x", main, "", "{}").isError)
        assertFalse(asked)
    }

    @Test
    fun aNumberFromCodeVouchesOnlyWhileAdmittedHereForItsExactFile() = runBlocking {
        val read: (String) -> String? = { files[it] }
        // Arrived with a record that says admitted, none of this device's: the answer's number vouches for nothing.
        val passed = Admission(listOf(Admission.Gate("tests pass twice", true, "")))
        val text = arrived(CodePackage("odds", 1, "instrument", "x", main, tests, admitted = passed))
        val answer = Evidence.codeLine("odds", 1, CodeTools.hash(text)) + "\nodds@1\nAnswer: 0.3376"
        assertFalse(AiCodeTools.admittedSource(read, deck, answer))
        val src = Evidence.Source("code_run", "{}", answer)
        assertTrue(Evidence.judge("Ash is in the opening hand 33.76% of the time.", listOf(src), "print", 0, admitted = { AiCodeTools.admittedSource(read, deck, it.content) }) is Evidence.Verdict.Refused)
        // Admitted here: it vouches, and the proof names the package.
        assertFalse(lib.admitInUse(deck, "odds").isError)
        val ran = lib.run(deck, "odds", "{}")
        assertTrue(AiCodeTools.admittedSource(read, deck, ran.content), ran.content)
        val v = Evidence.judge("Ash is in the opening hand 33.76% of the time.", listOf(Evidence.Source("code_run", "{}", ran.content)), "print", 0, admitted = { AiCodeTools.admittedSource(read, deck, it.content) })
        assertTrue(v is Evidence.Verdict.Proved && v.proven.proofs.single().code.startsWith("odds@1#"), "$v")
        // Its file changed by a byte: no longer.
        files[CodePaths.version(deck, "odds", 1)] = text.replace("var none", "var  none")
        assertFalse(AiCodeTools.admittedSource(read, deck, ran.content))
    }

    @Test
    fun aClassifierIsKeptAsAReadingOfItsOwnLabelledAiCode() = runBlocking {
        val classify = """
function main(args, ygo) { var out = {}; out['Ash, Maxx'] = 'hand trap'; out['Aluber, Fallen'] = 'engine'; out['Aluber, Ash'] = 'engine'; return { lines: [], answer: out }; }
"""
        val t = "ygo.test.case('engine', function () { ygo.test.eq(main({}, ygo).answer['Aluber, Fallen'], 'engine'); ygo.test.eq(ygo.comb(3, 1), 3); });"
        assertFalse(lib.propose(deck, "opener", "classifier", "what a hand is", classify, t, "{}").isError)
        val r = lib.reading(deck, "opener", "{}")
        assertFalse(r.isError, r.content)
        val kept = CodeReading.read(files[CodeReading.path(deck, "opener")])!!
        assertEquals(listOf("engine" to 2, "hand trap" to 1), kept.counts)
        assertTrue(kept.words().startsWith("Ai's code (opener@1)"), kept.words())
        // One in use by another name than its file says, as a sync may bring, leaves that one's reading as it is (B718).
        val was = files[CodeReading.path(deck, "opener")]
        files[CodePaths.version(deck, "closer", 1)] = files.getValue(CodePaths.version(deck, "opener", 1)).replace("'hand trap'", "'a trap'")
        files[CodePaths.manifest(deck)] = CodeCodec.write(CodeManifest(mapOf("opener" to 1, "closer" to 1)))
        assertFalse(lib.admitInUse(deck, "closer").isError)
        assertFalse(lib.reading(deck, "closer", "{}").isError)
        assertEquals(was, files[CodeReading.path(deck, "opener")])
        assertEquals("closer", CodeReading.read(files[CodeReading.path(deck, "closer")])!!.name)
    }

    @Test
    fun theAuthorsAndTheCriticsModelsAreRecordedAndTheSameOneIsSaid() = runBlocking {
        criticModel = "scripted-a"
        val apart = lib.propose(deck, "odds", "instrument", "the chance of a card", main, tests, "{}", author = "scripted-b")
        val a1 = lib.admittedHere(deck, "odds", 1)!!
        assertEquals("scripted-b", a1.author)
        assertEquals("scripted-a", a1.critic)
        assertFalse(a1.sameModel)
        assertTrue(Admission.SAME_MODEL !in apart.content && Admission.SAME_MODEL !in lib.list(deck).content)
        // The same model wrote it and judged it: said in the answer, its summary (the crew's review) and the library's line.
        val same = lib.propose(deck, "odds", "instrument", "the chance of a card", main, tests, "{}", author = "scripted-a")
        assertTrue(lib.admittedHere(deck, "odds", 2)!!.sameModel)
        assertTrue(Admission.SAME_MODEL in same.content && Admission.SAME_MODEL in same.summary, same.content)
        assertTrue(Admission.SAME_MODEL in lib.list(deck).content)
    }
}
