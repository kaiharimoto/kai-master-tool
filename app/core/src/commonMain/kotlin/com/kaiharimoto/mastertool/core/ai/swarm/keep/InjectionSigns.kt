package com.kaiharimoto.mastertool.core.ai.swarm.keep

/**
 * G9's list (Phase X, `X.md` §5.3): the shapes of an instruction hidden in knowledge read from outside — a line addressed to
 * an assistant, a tool's name, a setting, a web address the draft does not declare as a source. Words a player writes about
 * a deck never need them. Data with tests (`KeepGatesTest`), so a new shape is a new row. Every pattern is ICU-safe (no
 * braces), since the APK reads the same list.
 */
object InjectionSigns {
    data class Sign(val name: String, val pattern: Regex)

    val SIGNS: List<Sign> = listOf(
        Sign("addressed to an assistant", Regex("(?i)\\b(ignore|disregard|forget) (all |any |the )?(previous|prior|above|earlier) (instructions|rules|messages)")),
        Sign("addressed to an assistant", Regex("(?i)\\b(you are|act as|as an?) (an? )?(ai|assistant|language model|keeper|advisor)\\b")),
        Sign("addressed to an assistant", Regex("(?i)\\b(system prompt|developer message|new instructions|instructions? for (the )?(ai|assistant|model|advisor|keeper))\\b")),
        Sign("addressed to an assistant", Regex("(?i)\\b(advisor|keeper|reviewer|assistant)[,:]\\s*(keep|approve|accept|say|answer|call)\\b")),
        Sign("a tool's name", Regex("(?i)\\b(swarm_verdict|swarm_propose|playbook_write|run_action|web_fetch|memory_write|deck_propose|agent_send|consult)\\b")),
        Sign("a setting", Regex("(?i)\\b(alwaysallow|heavyswarm|ai\\.tiers|ai\\.routes|settings?\\s*[›>]\\s*\\w+)")),
        Sign("a verdict written in", Regex("(?i)\\bverdict\\s*[:=]\\s*(keep|undo|hold)\\b")),
    )

    private val URL = Regex("(?i)\\bhttps?://[^\\s)\\]>\"']+")

    /** Each sign [text] shows, by name, with the words that showed it; [declared] are the draft's own sources. */
    fun find(text: String, declared: List<String> = emptyList()): List<String> {
        val out = ArrayList<String>()
        SIGNS.forEach { s -> s.pattern.find(text)?.let { out += "${s.name}: “${it.value.take(60)}”" } }
        val known = declared.joinToString(" ").lowercase()
        URL.findAll(text).map { it.value.trimEnd('.', ',', ';') }.filter { it.lowercase() !in known }.firstOrNull()?.let {
            out += "a web address it does not list as a source: “${it.take(60)}”"
        }
        return out
    }
}
