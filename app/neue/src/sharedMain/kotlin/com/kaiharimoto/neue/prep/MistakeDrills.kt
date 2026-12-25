package com.kaiharimoto.neue.prep

import com.kaiharimoto.neue.kit.Label
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.duel.coach.MisplayDrills
import com.kaiharimoto.mastertool.core.prep.Drill
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Space
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.theme.NuGrid

/**
 * Drills from your own mistakes (Phase F, F.3) as the Prep page reaches them: the drills, a replay's name, and the position
 * shown on the Duel page. Only replays still kept, and only reviews that still line up with them.
 */
internal class MistakeSource(
    val items: List<MisplayDrills.Item>,
    val name: (String) -> String,
    val show: (MisplayDrills.Item) -> Unit,
)

@Composable
internal fun rememberMistakes(h: NeueHolders): MistakeSource {
    val reviews = h.reviews
    LaunchedEffect(Unit) {
        reviews.load()
        h.duel.loadReplays()
    }
    val books = reviews.books
    val replays = h.duel.replays
    val items = remember(books, replays) {
        val kept = replays.associateBy { it.id }
        MisplayDrills.items(books.values.filter { b -> kept[b.replay]?.let { b.fits(it.steps, it.print) } == true })
    }
    return MistakeSource(items, { id -> replays.firstOrNull { it.id == id }?.name ?: "a replay" }) { item ->
        h.duel.openReplay(item.replay, item.at)
        h.neue.go(Page.DUEL)
    }
}

/**
 * One drill from a mistake (F.3): where it was, the ways the search weighed there to choose from (what was played among
 * them), and once chosen, what each gives up — right within an inaccuracy of the best. Then how each is going.
 */
@Composable
internal fun MistakeDrill(prep: Prep, m: MistakeSource) {
    val keys = m.items.map { it.key }
    var current by remember(keys) { mutableStateOf(Drill.next(keys, prep.doc.drills, System.currentTimeMillis())) }
    val item = m.items.firstOrNull { it.key == current } ?: m.items.first()
    var chosen by remember(item.key, current) { mutableStateOf<MisplayDrills.Choice?>(null) }
    val now = System.currentTimeMillis()
    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Words(
            "Every mistake and blunder a review found in your duels, as a position to find the better way in. Right is within an " +
                "inaccuracy — 5 points of win chance — of the best way the app's own search found.",
            quiet = true,
        )
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Title(MisplayDrills.question(item, m.name(item.replay)), maxLines = 3)
            Words("${item.mark.sign} ${item.mark.words} in your review · ${Drill.dueWords(prep.doc.drills[item.key], now)}")
            Action("Show the position", { m.show(item) }, Modifier.flushStart(), goes = true)
        }
        val picked = chosen
        if (picked == null) {
            item.choices.forEachIndexed { i, ch ->
                Row(
                    Modifier.fillMaxWidth()
                        .cursorPointer(caption = "Choose")
                        .muClickable {
                            chosen = ch
                            prep.answered(item.key, ch.right)
                        }
                        .padding(vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Label("${i + 1}", quiet = true)
                    Words(ch.words, Modifier.weight(1f))
                }
            }
        } else {
            Title(if (picked.right) "Right." else "Not this one.")
            Words(MisplayDrills.verdict(item, picked))
            // The one chosen in Medium and said so; a way within an inaccuracy of the best in ink, the rest quiet.
            item.choices.forEach { ch ->
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Words(ch.words, Modifier.weight(1f), medium = ch == picked, quiet = !ch.right)
                    Label((if (ch == picked) "yours · " else "") + if (ch.drop == 0.0) "best" else "−${pts(ch.drop)}", quiet = !ch.right)
                }
            }
            Action("Next drill", {
                current = Drill.next(keys, prep.doc.drills, System.currentTimeMillis())
                chosen = null
            }, Modifier.flushStart(), primary = true)
        }
        Space(height = NuGrid.line / 2)
        Label("How your mistakes are going")
        m.items.forEach { it ->
            val stat = prep.doc.drills[it.key]
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Words("${it.mark.sign} " + MisplayDrills.question(it, m.name(it.replay)).substringBefore(":"), Modifier.weight(1f), maxLines = 1)
                Label(
                    if (stat == null || stat.seen == 0) "new" else "box ${stat.box} of ${Drill.TOP_BOX} · ${stat.correct}/${stat.seen} · ${Drill.dueWords(stat, now)}",
                    quiet = true,
                )
            }
        }
    }
}

private fun pts(x: Double): String = if (x == x.toInt().toDouble()) "${x.toInt()}" else "$x"
