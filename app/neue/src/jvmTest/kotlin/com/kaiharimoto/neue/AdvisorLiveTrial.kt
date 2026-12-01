package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.crew.Routes
import com.kaiharimoto.mastertool.core.ai.eval.AdvisorTrial
import com.kaiharimoto.mastertool.core.ai.eval.EvalSets
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.ai.SecretStore
import com.kaiharimoto.neue.ai.advisorTrial
import com.kaiharimoto.neue.ai.secretKey
import com.kaiharimoto.neue.ai.listModelsOf
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.runBlocking
import java.io.File
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * O.3's measurement, live (`O.md` §11): the newest Sonnet with the newest Opus as its advisor against the newest Opus
 * alone, on [AdvisorTrial.SETS], through the app's own runner. It spends real money, so it runs only with
 * `NEUE_LIVE_ADVISOR=1` and an Anthropic key in `ANTHROPIC_API_KEY`; its reading is printed and written to
 * `build/advisor-trial.txt` for the release notes.
 */
class AdvisorLiveTrial {
    @Test
    fun sonnetWithAnOpusAdvisorAgainstOpusAlone(): Unit = runBlocking {
        if (System.getenv(AdvisorTrial.ENV) != "1") return@runBlocking
        val key = System.getenv("ANTHROPIC_API_KEY") ?: return@runBlocking
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        val conn = AiConnection("c-advisor-live", "anthropic", model = "")
        // The key only for the run, then gone from this machine's store.
        SecretStore.put(h.ai.secretKey(conn.id), key)
        try {
            h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
            val models = h.ai.listModelsOf(conn) ?: error("The models could not be read.")
            fun newest(f: String) = Routes.newest(models, f) ?: error("No $f model is offered.")
            val (exec, adv, alone) = Triple(newest(AdvisorTrial.EXECUTOR), newest(AdvisorTrial.ADVISOR), newest(AdvisorTrial.ALONE))
            val sets = AdvisorTrial.SETS.map { EvalSets.byId(it)!! }
            val (advised, single) = h.ai.advisorTrial(sets, conn.copy(model = exec), exec, adv, alone)
            val text = AdvisorTrial.read(advised, single).words("$exec + $adv as advisor", "$alone alone").joinToString("\n")
            println(text)
            File("build/advisor-trial.txt").writeText(text + "\n")
            assertTrue(advised.items.isNotEmpty() && single.items.isNotEmpty())
        } finally {
            SecretStore.remove(h.ai.secretKey(conn.id))
        }
    }
}
