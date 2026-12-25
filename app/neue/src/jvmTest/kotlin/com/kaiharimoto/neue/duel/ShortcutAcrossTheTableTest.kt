package com.kaiharimoto.neue.duel

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.DesktopComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.runDesktopComposeUiTest
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelPrefs
import com.kaiharimoto.mastertool.core.duel.DuelVerb
import com.kaiharimoto.mastertool.core.duel.DuelVerbs
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import com.kaiharimoto.mastertool.core.duel.effects.DeclareKind
import com.kaiharimoto.mastertool.core.duel.effects.Decision
import com.kaiharimoto.mastertool.core.duel.effects.FxSamples
import com.kaiharimoto.mastertool.core.duel.effects.FxSamples.U
import com.kaiharimoto.mastertool.core.duel.effects.FxSource
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.MenuSpec
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/**
 * B154: a table two people share, seen by the second seat alone while the first uses its effects there. The window named what the
 * seat that chooses may see, whoever was at the screen. As `duel_eyes.rs` holds the Rust app.
 */
@OptIn(ExperimentalTestApi::class)
class ShortcutAcrossTheTableTest {
    private class Host : TableHost {
        override val duel = Duels(MemoryDuelStore())
        override val cards = CardIndex.build(FxSamples.cards)
        override val duelPrefs = DuelPrefs(knowledge = DuelPrefs.KNOW_SEAT)
        override val foil = "off"
        override fun updateDuelPrefs(change: (DuelPrefs) -> DuelPrefs) = Unit
        override fun note(text: String) = Unit
        override fun menu(spec: MenuSpec) = Unit
        override val keysHere = true
        override val ai: TableAi? = null
        override val voice: TableVoice? = null
        override val cardExtra: (@Composable (Card) -> Unit)? = null
    }

    /** The samples' table from the second seat's chair, drawn. */
    private fun across(width: Int, height: Int, phone: Boolean, block: DesktopComposeUiTest.(Duels) -> Unit) = runDesktopComposeUiTest(width, height) {
        val h = Host()
        val d = h.duel
        d.catalog = FxSamples.catalog
        d.writtenEffects = { FxSamples.written() }
        d.game = FxSamples.game()
        d.bottom = 1
        setContent {
            CompositionLocalProvider(LocalDensity provides Density(1f), LocalTouchFirst provides phone, LocalPhone provides phone) {
                NuTheme(NuLook.LIGHT) {
                    Box(Modifier.requiredSize(width.dp, height.dp)) {
                        d.game?.let { DuelPlayArea(h, d, it, if (phone) FormFactor.PHONE else FormFactor.DESK, phone = phone) }
                    }
                }
            }
        }
        waitForIdle()
        assertEquals(setOf(1), d.eyes.viewers)
        block(d)
    }

    /** Everything the window says or tells a screen reader now. */
    private fun DesktopComposeUiTest.said(): String {
        waitForIdle()
        return onAllNodes(SemanticsMatcher("any") { true }, useUnmergedTree = true).fetchSemanticsNodes().joinToString("\n") { n -> n.config.joinToString { "${it.value}" } }
    }

    private fun DesktopComposeUiTest.unnamed(d: Duels, at: String, but: Set<String> = emptySet()) {
        val words = said() + "\n" + d.problem + "\n" + d.shortcutPart.hint + "\n" + d.shortcutPart.waitingWords()
        (UNSEEN - but).forEach { name -> assertFalse(name in words, "$at: $name in ${words.lines().filter { name in it }}") }
    }

    private fun question(d: Duels): Decision = assertNotNull(d.shortcutPart.question, "the window asks: ${d.problem}").decision

    /** The window's keys walked, and a name typed that is there and one that is not: told the same. */
    private fun DesktopComposeUiTest.lookedOver(d: Duels, at: String) {
        unnamed(d, at)
        repeat((question(d) as? Decision.Cards)?.among?.size ?: 4) {
            d.shortcutPart.key(DeskAction.SHORTCUT_RIGHT)
            unnamed(d, "$at, its keys walked")
        }
        val told = listOf("Gatekeeper Echo", "Gatekeeper Nobody").map { name ->
            assertFalse(d.shortcutPart.typedAnswer(name), "$at: $name is not one it can be told of")
            d.shortcutPart.hint?.replace(name, "it")
        }
        assertEquals(told[0], told[1], at)
    }

    private fun goesOn(d: Duels) {
        if (!d.choosing) assertTrue(d.resolveByShortcut(all = false), "${d.problem}")
    }

    private fun DesktopComposeUiTest.calls(d: Duels, picked: Int) {
        assertTrue(d.useShortcut(U.HERALD), "${d.problem}")
        lookedOver(d, "which effect")
        assertTrue(d.shortcutPart.typedAnswer("call"))
        goesOn(d)
        lookedOver(d, "call")
        val q = assertIs<Decision.Cards>(question(d))
        d.shortcutPart.togglePick(q.among.indexOf(picked))
        unnamed(d, "picked")
        assertTrue(d.shortcutPart.confirm(), "${d.problem}")
        assertIs<Decision.Zone>(question(d))
        unnamed(d, "where it goes")
        d.shortcutPart.back()
        unnamed(d, "a choice back")
    }

    @Test
    fun theOtherSeatsQuestionsNameNothingThisOneHasNotSeenOnTheDesk() = across(1920, 1080, phone = false) { d -> calls(d, U.ECHO_HAND) }

    @Test
    fun norACardOfItsDeck() = across(1920, 1080, phone = false) { d -> calls(d, U.ECHO_DECK_1) }

    @Test
    fun norOnAPhone() = across(411, 890, phone = true) { d -> calls(d, U.ECHO_HAND) }

    /** Both hands and the Set cards are for whoever holds both seats: nothing is held back there, and a name typed finds its card. */
    @Test
    fun aSeatAtItsOwnTableReadsItsOwnCards() = across(1920, 1080, phone = false) { d ->
        d.bottom = 0
        waitForIdle()
        assertTrue(d.useShortcut(U.HERALD) && d.shortcutPart.typedAnswer("call"))
        goesOn(d)
        assertTrue("Gatekeeper Echo" in said())
        assertTrue(d.shortcutPart.typedAnswer("Gatekeeper Echo"))
        assertEquals(1, d.shortcutPart.picks.size)
    }

    /** `U` on a face-down card says the same whether or not anything is written for it. */
    @Test
    fun anUnseenCardIsRefusedInTheSameWordsWhateverIsWrittenForIt() = across(1920, 1080, phone = false) { d ->
        val set = listOf(U.ECHO_HAND, U.VELL_HAND)
        set.forEachIndexed { i, u ->
            assertTrue(d.act(listOf(DuelAction.Move(u, Place.Zone(0, ZoneKind.MONSTER, 2 + i), CardPosition.FACE_DOWN_DEF, "place")), 0), "${d.problem}")
        }
        waitForIdle()
        set.forEach { u ->
            for (ask in listOf({ d.useShortcut(u) }, { d.verb(u, DuelVerb.SHORTCUT) })) {
                d.problem = null
                assertFalse(ask())
                assertEquals(DuelVerbs.UNSEEN, d.problem)
                assertFalse(d.choosing)
            }
            assertFalse(DuelVerb.SHORTCUT in verbMenu(d, d.game!!.state, u, playsBoth = false)?.verbs.orEmpty())
        }
        // Several picked, the card among them: the way round what one card's verb asks.
        d.selection = set.toSet()
        assertFalse(d.verb(set[0], DuelVerb.SHORTCUT))
        assertEquals(DuelVerbs.UNSEEN, d.problem)
    }

    /** A waiting trigger's question is still whose it is, with its card unnamed; and so is the order several go on the chain in. */
    @Test
    fun aWaitingTriggerIsCalledByWhereItIs() = across(1920, 1080, phone = false) { d ->
        val s = d.game!!.state
        val of = FxSource(U.ECHO_HAND, "e1", "Draw")
        val yes = assertIs<Decision.YesNo>(d.shortcutPart.told(s, Decision.YesNo("Use Gatekeeper Echo?", of, by = 0), 0))
        assertFalse("Echo" in yes.why, yes.why)
        assertEquals(0, yes.by)
        assertTrue(yes.why.startsWith("Use an effect of the card in "), yes.why)
        val seen = Decision.YesNo("Use Gatekeeper Herald?", FxSource(U.HERALD, "e1", "Call"), by = 0)
        assertEquals(seen, d.shortcutPart.told(s, seen, 0))
        assertEquals(Place.Pile(0, PileKind.HAND), (s.placeOf(U.ECHO_HAND) as Place.Pile).copy(at = null))
    }

    /** A name declared: those this screen has seen are offered, and typing one that is only in a hidden hand finds nothing. */
    @Test
    fun aDeclarationOffersOnlyNamesSeenHere() = across(1920, 1080, phone = false) { d ->
        assertTrue(d.useShortcut(U.HERALD))
        val names = Decision.Declare(DeclareKind.NAME, listOf("Gatekeeper Echo", "Gatekeeper Herald"), open = true)
        assertFalse(d.shortcutPart.mayDeclare(names, "Gatekeeper Echo"))
        assertTrue(d.shortcutPart.mayDeclare(names, "Gatekeeper Herald"))
    }

    private companion object {
        /** Cards of the samples' first seat nobody across the table has seen a copy of. */
        val UNSEEN = setOf("Gatekeeper Echo", "Gatekeeper Toll", "Gatekeeper Gate", "Gatekeeper Oath", "Gatekeeper Colossus")
    }
}
