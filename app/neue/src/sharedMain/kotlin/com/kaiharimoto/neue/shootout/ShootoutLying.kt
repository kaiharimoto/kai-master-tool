package com.kaiharimoto.neue.shootout

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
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
import com.kaiharimoto.neue.kit.holdOver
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
 * [title] over the [hands], and [asks] and [more] beside them, from their top with each hand they are [about]: drawn up for a
 * reason, they began the next hand with its best answers out of sight. No answer moves while a card is read. Its words stand
 * under [oneHand], which the width keeps small; under the question of a [pair]; and for theirs over yours over the title,
 * until they are put away.
 *
 * With large letters what stands over the hands and in them leaves the cards nothing (B1194): then the hands keep their room and
 * this side is drawn up by a finger, which answers a coin flip no more, being the same movement.
 */
@Composable
internal fun HandsBeside(
    h: NeueHolders, title: String, about: Any?, oneHand: Boolean, pair: Boolean = false, said: String? = null, swipes: Boolean = true,
    handsModifier: (up: () -> Boolean) -> Modifier = { Modifier }, hands: @Composable BoxWithConstraintsScope.() -> Unit,
    more: @Composable ColumnScope.() -> Unit = {}, asks: @Composable ColumnScope.() -> Unit,
) {
    val s = h.shootout
    val reading = s.reading
    BoxWithConstraints(Modifier.fillMaxSize().padding(horizontal = 12.dp, vertical = 4.dp)) {
        val beside = if (pair) maxWidth / 3 else maxWidth * 2 / 5
        val scroll = key(about) { rememberScrollState() }
        val drawn = { scroll.maxValue in 1 until Int.MAX_VALUE }
        Row(Modifier.fillMaxSize(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Box(Modifier.weight(1f).fillMaxHeight()) {
                key(about) {
                    BoxWithConstraints(Modifier.fillMaxSize()) {
                        val room = maxHeight
                        HandsRoom(
                            room, handsLeast(oneHand), Modifier.fillMaxWidth().verticalScroll(scroll, enabled = drawn()),
                            title = { Title(title, maxLines = 2) },
                            hands = { BoxWithConstraints(Modifier.fillMaxSize().then(handsModifier { !drawn() }), content = hands) },
                            strip = { if (oneHand) ReadingStrip(reading, said, swipes, READ_LYING, up = !drawn()) },
                        )
                    }
                }
                if (reading != null && !oneHand && !pair) {
                    Box(Modifier.holdOver().cursorPointer(caption = "Put its words away").muClickable { s.reading = null }) {
                        ReadingStrip(reading, lying = READ_LYING)
                    }
                }
            }
            key(about) {
                Column(
                    Modifier.width(beside).fillMaxHeight().verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    asks()
                    // Under theirs over yours no card is read there: it is as high as its words, and in sight under the answers.
                    if (!oneHand) ReadingStrip(if (pair) reading else null, said, swipes, if (pair) READ_LYING else Dp.Unspecified, up = !drawn())
                    more()
                }
            }
        }
    }
}

/** The least room hands have there, their heads and their cards' words with them, as large as the letters are: one, or more. */
@Composable
private fun handsLeast(one: Boolean): Dp = (if (one) 116.dp else 212.dp) * ((1f + LocalDensity.current.fontScale) / 2f)

/** [title], [hands] and [strip] one under another in [room]: the hands have what the others leave of it, and never less than [least]. */
@Composable
private fun HandsRoom(room: Dp, least: Dp, modifier: Modifier, title: @Composable () -> Unit, hands: @Composable () -> Unit, strip: @Composable () -> Unit) {
    Layout(contents = listOf(title, hands, strip), modifier = modifier) { (over, middle, under), given ->
        val gap = 8.dp.roundToPx()
        val wide = given.copy(minHeight = 0, maxHeight = Constraints.Infinity)
        val first = over.map { it.measure(wide) }
        val last = under.map { it.measure(wide) }
        val taken = first.sumOf { it.height + gap } + last.sumOf { it.height + gap }
        val tall = maxOf(room.roundToPx() - taken, least.roundToPx())
        val between = middle.map { it.measure(Constraints.fixed(given.maxWidth, tall)) }
        layout(given.maxWidth, taken + tall) {
            var y = 0
            (first + between + last).forEach { it.place(0, y); y += it.height + gap }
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
