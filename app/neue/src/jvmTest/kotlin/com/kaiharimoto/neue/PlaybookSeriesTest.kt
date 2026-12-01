package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.code.Admission
import com.kaiharimoto.mastertool.core.ai.code.CodeCodec
import com.kaiharimoto.mastertool.core.ai.code.CodeManifest
import com.kaiharimoto.mastertool.core.ai.code.CodePackage
import com.kaiharimoto.mastertool.core.ai.code.CodePaths
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.runBlocking
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertTrue

/** W.4's `prior` arm (the review of slice f): a package not admitted on this device never feeds a search seat. */
class PlaybookSeriesTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @Test
    fun aPriorFromAPackageNotAdmittedHereIsRefused() = runBlocking {
        val h = TestHolders.make(scope)
        val deck = "d-prior-" + UUID.randomUUID()
        // Arrived from another device saying it was admitted there: no record of this device's.
        val passed = Admission(listOf(Admission.Gate("tests pass twice", true, "")))
        val main = "function main(args, ygo) { return { lines: [], answer: { 'Ash Blossom': 0.6 } }; }"
        val p = CodePackage("theirhand", 1, "prior", "their hand", main, "", admitted = passed)
        h.ai.files.write(CodePaths.version(deck, p.name, p.version), CodeCodec.write(p))
        h.ai.files.write(CodePaths.manifest(deck), CodeCodec.write(CodeManifest(mapOf(p.name to p.version))))
        val r = h.playbookSeries.priorOf(deck, "theirhand")
        assertTrue(r.isFailure && "not admitted" in (r.exceptionOrNull()?.message ?: ""), "${r.exceptionOrNull()?.message}")
    }
}
