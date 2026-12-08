package com.kaiharimoto.mastertool.core.ai.lab

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.Compaction
import com.kaiharimoto.mastertool.core.ai.memory.Persona
import com.kaiharimoto.mastertool.core.ai.prompt.PromptBuilder
import com.kaiharimoto.mastertool.core.ai.skills.BuiltInSkills
import com.kaiharimoto.mastertool.core.ai.skills.DeckSkills
import com.kaiharimoto.mastertool.core.ai.skills.Skills
import kotlin.test.Test

class ScratchSizeTest {
    @Test
    fun sizes() {
        val sys = PromptBuilder.system(PromptBuilder.Setup("Ai", Persona.default(), "", "", Skills.index(BuiltInSkills.upTo(3)), "desktop", mode = AiSession.MODE_WRITE))
        val barred = AiTools.barredIn(AiSession.MODE_WRITE)
        val tools = AiTools.offered(3).filter { it.name !in barred }
        val all = AiTools.offered(3)
        println("SCRATCH system chars=${sys.length} tokens~${sys.length / 4}")
        println("SCRATCH write tools n=${tools.size} chars=${Compaction.toolChars(tools)} tokens~${Compaction.toolChars(tools) / 4}")
        println("SCRATCH all tools n=${all.size} chars=${Compaction.toolChars(all)}")
        println("SCRATCH skill write-guide chars=${DeckSkills.WRITE_GUIDE.length}")
        println("SCRATCH sections=" + Regex("(?m)^## (.+)$").findAll(sys).map { it.groupValues[1] }.toList())
        val write = setOf("reader_guide", "memory_read", "memory", "get_deck", "get_siding", "get_web", "card_info", "rulings", "resolve_cards", "hand_odds", "calculate", "skill_view", "search_cards", "todo_write", "playbook_search", "playbook_read")
        val few = tools.filter { it.name in write }
        println("SCRATCH write-only tools n=${few.size} chars=${Compaction.toolChars(few)}")
        println("SCRATCH biggest=" + tools.sortedByDescending { Compaction.toolChars(listOf(it)) }.take(12).map { it.name + ":" + Compaction.toolChars(listOf(it)) })
    }
}
