package com.kaiharimoto.neue.duel

import androidx.compose.runtime.Composable
import com.kaiharimoto.mastertool.core.duel.DuelPrefs
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.neue.kit.MenuSpec

/** A table with no app about it: nothing kept, no Ai, no voice, no pool. */
internal class BareTable : TableHost {
    override val duel = Duels(MemoryDuelStore())
    override val cards = CardIndex.EMPTY
    override val duelPrefs = DuelPrefs()
    override val foil = "off"
    override fun updateDuelPrefs(change: (DuelPrefs) -> DuelPrefs) = Unit
    override fun note(text: String) = Unit
    override fun menu(spec: MenuSpec) = Unit
    override val keysHere = true
    override val ai: TableAi? = null
    override val voice: TableVoice? = null
    override val cardExtra: (@Composable (Card) -> Unit)? = null
}
