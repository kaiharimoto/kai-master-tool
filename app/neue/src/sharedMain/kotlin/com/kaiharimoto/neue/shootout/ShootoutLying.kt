package com.kaiharimoto.neue.shootout

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.BoxWithConstraintsScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.shootout.bench.ShootoutWords
import com.kaiharimoto.mastertool.core.shootout.bench.TrialDraws
import com.kaiharimoto.mastertool.core.shootout.model.Answer
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.muClickable

/*
 * Shootout on a phone lying down (B105). The window is some 390 dp high there, and what is asked of a hand, its five answers
 * and the card being read took all of it: the hands had no height, and people answered about cards they never saw. So the
 * hands stand on the left and what is asked on the right, where it scrolls.
 */

/** Whether the window is a phone's lying down: its own shape, never the page's, which a keyboard makes shorter. */
@Composable
internal fun lyingDown(h: NeueHolders): Boolean = LocalPhone.current && !h.neue.posture.isTall

/** An answer's own line, a finger's least; and the strip a card is read in, three lines and the top of the next. */
private val ANSWER_ROW = 44.dp
private val READ_LYING = 88.dp

/**
 * [title] over the [hands], and [asks] beside them. The card being read has its words under [oneHand], which the width keeps
 * small, so the answers stay where they are; two hands have the height, and there its words come first while it is read.
 */
@Composable
internal fun HandsBeside(
    reading: Card?, title: String, oneHand: Boolean, narrowAsks: Boolean, handsModifier: Modifier = Modifier,
    hands: @Composable BoxWithConstraintsScope.() -> Unit, asks: @Composable ColumnScope.() -> Unit,
) {
    BoxWithConstraints(Modifier.fillMaxSize().padding(horizontal = 12.dp, vertical = 4.dp)) {
        val beside = if (narrowAsks) maxWidth / 3 else maxWidth * 2 / 5
        Row(Modifier.fillMaxSize(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Column(Modifier.weight(1f).fillMaxHeight(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Title(title, maxLines = 2)
                BoxWithConstraints(Modifier.weight(1f).fillMaxWidth().then(handsModifier), content = hands)
                if (oneHand) ReadingStrip(reading, READ_LYING)
            }
            Column(
                Modifier.width(beside).fillMaxHeight().verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                if (!oneHand && reading != null) ReadingStrip(reading, READ_LYING)
                asks()
                if (!oneHand && reading == null) ReadingStrip(null, READ_LYING)
            }
        }
    }
}

/** A rating's hands there, theirs over yours: each head as tall as its own press, and the cards what is left. */
@Composable
internal fun HandsLying(
    h: NeueHolders, mine: TrialDraws.Shown, theirs: TrialDraws.Shown?, drawMine: () -> Unit, drawTheirs: () -> Unit,
    roles: Boolean = false, deciding: Int? = null, onMark: ((Int) -> Unit)? = null,
) {
    val gap = 6.dp
    Column(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(gap)) {
        if (theirs != null) {
            HandHead(handWords("Their hand", theirs), "Draw for them", "", true) { drawTheirs() }
            BoxWithConstraints(Modifier.weight(0.38f, fill = false).fillMaxWidth()) {
                Hand(h, theirs, maxWidth, maxHeight, gap, true, oneRow = true)
            }
        }
        HandHead(handWords("Your hand", mine), if (theirs != null) "Draw for you" else "Draw a card", "", true) { drawMine() }
        BoxWithConstraints(Modifier.weight(0.62f, fill = false).fillMaxWidth()) {
            Hand(h, mine, maxWidth, maxHeight, gap, true, roles = roles, deciding = deciding, onMark = onMark, oneRow = true)
        }
    }
}

/** The question over its five answers, each on a line of its own a finger can press, whose own height parts them from it. */
@Composable
internal fun AnswerList(thinking: Boolean, onAnswer: (Answer) -> Unit, alone: Boolean, aiSaid: Answer? = null, aiName: String = "") {
    Column(Modifier.fillMaxWidth()) {
        Words(ShootoutWords.question(alone))
        ShootoutWords.SCALE.forEach { a ->
            key(a) {
                val label = ShootoutWords.label(a, alone)
                Row(
                    Modifier
                        .fillMaxWidth()
                        .height(ANSWER_ROW)
                        .cursorPointer(caption = label, showsWords = true, enabled = !thinking)
                        .muClickable(enabled = !thinking) { onAnswer(a) },
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    // Ai's answer is "this one": its words in Medium, and its name in the band's place.
                    Words(label, Modifier.weight(1f), medium = a == aiSaid)
                    if (a == aiSaid) Label(aiName) else Label(ShootoutWords.band(a), quiet = true)
                }
            }
        }
    }
}
