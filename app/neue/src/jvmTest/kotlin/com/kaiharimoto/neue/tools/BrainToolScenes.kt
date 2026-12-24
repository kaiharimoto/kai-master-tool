package com.kaiharimoto.neue.tools

import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.playbook.Check
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookPaths
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.tools.DeckToolScenes.badly
import com.kaiharimoto.neue.tools.DeckToolScenes.call

/** A deck's brain read, and what Ai's runs used with none kept: a run's own time would be another at each writing. */
object BrainToolScenes {
    private val book = Playbook(
        "deck-lanterns",
        entries = listOf(
            Play("line-1", Play.Kind.LINE, "One Warden", "The whole line.", cards = listOf("Lantern Warden"), needs = listOf("Lantern Warden"), confidence = Play.Confidence.VERIFIED,
                check = Check(tool = Check.ENGINE, at = 1, deck = "another version"), sources = listOf(Source("course ch. 1"))),
            Play("line-2", Play.Kind.LINE, "Two Wardens", "The other line.", cards = listOf("Lantern Warden"), confidence = Play.Confidence.SHOWN, sources = listOf(Source("replay 3"))),
        ) + (1..30).map { Play("principle-$it", Play.Kind.PRINCIPLE, "Rule $it", "Keep to it.", cards = if (it % 2 == 0) listOf("Lantern Keeper") else emptyList(), sources = listOf(Source("the person"))) },
        next = 40,
    )
    private val files = mapOf(
        "ai/${PlaybookPaths.of("deck-lanterns")}" to PlaybookCodec.write(book),
        "ai/${PlaybookPaths.of("deck-field")}" to "{ not one",
        "ai/${AiMemory.path(MemoryKind.GUIDE, "deck-lanterns")}" to "Plan: Lead with [[Lantern Warden]].\n§\nThe Warden opens 40% of hands.",
    )

    val scenes: List<Scene> = listOf(
        Scene(
            "a brain read", DeckToolScenes.decks, "deck-lanterns", session = DeckToolScenes.chat(), files = files,
            calls = badly("brain_state", "deck_id" to 7) + badly("brain_search", "from" to "far") + badly("brain_read", "ids" to 7) + listOf(
                call("brain_state", "deck_id" to "open"),
                call("brain_state", "deck_id" to "deck-tide"),
                call("brain_state", "deck_id" to "deck-field"),
                call("brain_search", "from" to 31),
                call("brain_search", "from" to 99),
                call("brain_search", "from" to -4),
                call("brain_search", "query" to "warden line"),
                call("brain_search", "state" to "said"),
                call("brain_search", "state" to "stale"),
                call("brain_search", "state" to "sung"),
                call("brain_search", "layer" to "guide"),
                call("brain_search", "card" to "lantern keeper"),
                call("brain_read", "ids" to listOf("p:line-1", " p:line-2 ", "p:gone")),
            ),
        ),
        Scene("no saved deck", session = DeckToolScenes.chat(), calls = listOf(call("brain_state"), call("brain_search"))),
        Scene("no connection", session = DeckToolScenes.chat(), calls = badly("usage_status")),
        Scene(
            "nothing used yet", session = DeckToolScenes.chat(),
            settings = DeckToolScenes.ai { it.copy(connections = listOf(
                AiConnection("c-1", "anthropic", label = "Mine", model = "m-1"), AiConnection("c-2", "ollama", label = "", model = "m-2"), AiConnection("c-3", "claude-code", label = "", model = ""),
            )) },
            calls = listOf(call("usage_status")),
        ),
    )
}
