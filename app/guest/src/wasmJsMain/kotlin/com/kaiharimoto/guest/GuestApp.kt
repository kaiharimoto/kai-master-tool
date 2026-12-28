package com.kaiharimoto.guest

import com.kaiharimoto.neue.kit.LocalHardwareKeyboard
import androidx.compose.ui.unit.Density
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.duel.lounge.LineAlive
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeAuth
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeRules
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeWire
import com.kaiharimoto.mastertool.core.duel.lounge.SeatAway
import com.kaiharimoto.mastertool.core.duel.lounge.Viewer
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.neue.duel.ConcedeButton
import com.kaiharimoto.neue.duel.canConcede
import com.kaiharimoto.neue.duel.OfflineNet
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.LocalTextFocus
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.MenuLayer
import com.kaiharimoto.neue.kit.TextFocus
import com.kaiharimoto.neue.duel.Duels
import com.kaiharimoto.neue.lounge.LoungeClient
import com.kaiharimoto.neue.lounge.LoungeAiHears
import com.kaiharimoto.neue.lounge.LoungeLobby
import com.kaiharimoto.neue.lounge.asksAi
import com.kaiharimoto.neue.lounge.RoomTableArea
import com.kaiharimoto.neue.lounge.TableKeys
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.JsonPrimitive
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Working
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.holdOver
import com.kaiharimoto.neue.kit.hold

/** Where the friend is on the page. */
private enum class Screen { LOBBY, DECKS, TABLE }

/** How far in: the passcode, a name, the cards arriving, the Lounge. */
private sealed interface Stage {
    data object Checking : Stage
    data object Passcode : Stage
    data object Name : Stage
    data class Loading(val what: String) : Stage
    data object In : Stage
    data class Away(val why: String) : Stage
}

/**
 * The Lounge's page (`docs/LOUNGE.md`): kai's passcode once, a nickname once, then the lobby, the friend's decks, and
 * the table — Neue's own ([DuelPlayArea]), held on kai's computer, sent here as this member may see it.
 */
@Composable
fun GuestApp() {
    NuTheme(if (prefersDark) NuLook.DARK else NuLook.LIGHT) {
        val host = remember { GuestHost() }
        var stage by remember { mutableStateOf<Stage>(Stage.Checking) }
        var socket by remember { mutableStateOf<LoungeSocket?>(null) }
        val client = remember { LoungeClient(host.duel, send = { w -> socket?.send(w) }, away = { OfflineNet() }).also { host.lounge = it } }
        val scope = rememberCoroutineScope()
        val deck = remember { HeldDeck() }
        // The name last tried: a refused one is shown again to change, not typed again.
        var tried by remember { mutableStateOf("") }

        // A dropped connection is tried again, quietly, for as long as a seat is held for its player.
        var reconnecting by remember { mutableStateOf(false) }
        var waited by remember { mutableStateOf(0L) }
        var tries by remember { mutableStateOf(0) }
        var knocks by remember { mutableStateOf(0) }
        var turnedAway by remember { mutableStateOf(false) }

        // Why the passcode is asked for, where it was given before.
        var askedAgain by remember { mutableStateOf<String?>(null) }

        // Whoever comes back without the seat they had in a duel is told why (B860).
        val away = remember { SeatAway(Duels.now()) }
        LaunchedEffect(Unit) { while (true) { delay(SeatAway.BEAT_MS); away.beats(Duels.now()) } }
        // A line that died without a word is found out here, and another opened in its place.
        val line = remember { LineAlive() }
        LaunchedEffect(Unit) {
            while (true) {
                delay(LineAlive.LOOK_MS)
                if (stage is Stage.In && !reconnecting) when (line.looks(Duels.now())) {
                    LineAlive.Does.ASK -> socket?.send(LoungeWire.Beat)
                    LineAlive.Does.LET_GO -> socket?.lost()
                    LineAlive.Does.NOTHING -> Unit
                }
            }
        }

        fun connect(nick: String, again: Boolean = false) {
            if (nick.isNotBlank()) tried = nick
            if (!again) { stage = Stage.Loading("Joining the Lounge…"); turnedAway = false }
            socket?.close()
            lateinit var mine: LoungeSocket
            mine = LoungeSocket(
                onOpen = { mine.send(LoungeWire.Hi(nick = nick, token = Kept.get(TOKEN))) },
                onHear = { w ->
                    line.hears(Duels.now(), w == LoungeWire.Beat)
                    client.hear(w)
                    when (w) {
                        is LoungeWire.Seated -> away.back(client.lounge, w.seat, Duels.now())?.let { host.notice = it }
                        is LoungeWire.Welcome -> {
                            Kept.put(TOKEN, w.token); Kept.put(NICK, nick.ifBlank { Kept.get(NICK) })
                            stage = Stage.In; reconnecting = false; waited = 0; tries = 0; knocks = 0
                            deck.away = false
                            line.opened(Duels.now())
                            client.ask(LoungeWire.Decks)
                        }
                        is LoungeWire.Rejected -> { deck.away = true; turnedAway = true; reconnecting = false; stage = Stage.Away(w.reason) }
                        // A name refused (taken, not a name): asked again, and so it is where it was taken while the connection was gone.
                        is LoungeWire.Refused -> if (stage !is Stage.In || reconnecting) {
                            if (reconnecting) { reconnecting = false; waited = 0; tries = 0; client.lost() }
                            stage = Stage.Name
                        }
                        else -> Unit
                    }
                },
                onClose = { code, why ->
                    fun lost() {
                        if (stage is Stage.In && waited < RECONNECT_FOR_MS) {
                            reconnecting = true
                            val pause = RECONNECT_STEPS_MS.getOrElse(tries) { RECONNECT_STEPS_MS.last() }
                            tries++
                            waited += pause
                            scope.launch { delay(pause); if (reconnecting) connect("", again = true) }
                        } else {
                            reconnecting = false
                            client.lost()
                            // kai's computer may only sleep, where no seat is lost: the page knocks on by itself for an hour, and
                            // whoever is there can still ask.
                            val on = knocks < KNOCKS
                            stage = Stage.Away(if (on) why + KNOCKING else why)
                            if (on) {
                                knocks++
                                scope.launch { delay(RECONNECT_STEPS_MS.last()); if (socket === mine && stage is Stage.Away) connect("", again = true) }
                            }
                        }
                    }
                    // A socket this page replaced, or one turned away, says nothing more.
                    if (socket === mine && !turnedAway) {
                        away.dropped(client.lounge, client.me, Duels.now())
                        deck.away = true
                        if (code != LoungeAuth.NOT_LET_IN) lost()
                        else scope.launch {
                            val (status, _) = runCatching { ask("/api/me") }.getOrDefault(0 to "")
                            when {
                                socket !== mine || turnedAway -> Unit
                                LoungeAuth.asksAgain(code, status) -> {
                                    reconnecting = false; waited = 0; tries = 0
                                    client.lost()
                                    askedAgain = LoungeAuth.ASKED_AGAIN
                                    stage = Stage.Passcode
                                }
                                else -> lost()
                            }
                        }
                    }
                },
            )
            socket = mine
        }

        LaunchedEffect(Unit) {
            val (status, _) = runCatching { ask("/api/me") }.getOrDefault(0 to "")
            if (status != 204) { stage = Stage.Passcode; return@LaunchedEffect }
            stage = Stage.Loading("Fetching the cards…")
            loadCards(host)
            // A friend who has been here before comes back under their token, with no name to type.
            stage = if (Kept.get(TOKEN) != null) Stage.Loading("Joining the Lounge…").also { connect("") } else Stage.Name
        }

        val base = LocalDensity.current
        val asked = remember { textScale }
        CompositionLocalProvider(LocalDensity provides Density(base.density, base.fontScale * asked), LocalHardwareKeyboard provides !coarsePointer) {
        Box(Modifier.fillMaxSize().hold()) {
            when (val s = stage) {
                Stage.Checking -> Unit
                is Stage.Loading -> Centered { Working(s.what) }
                Stage.Passcode -> PasscodeScreen(askedAgain) {
                    scope.launch {
                        val back = askedAgain != null && Kept.get(TOKEN) != null
                        askedAgain = null
                        stage = Stage.Loading("Fetching the cards…"); loadCards(host)
                        // Whoever was in a moment ago comes back under their token, with no name to type.
                        if (back) connect("") else stage = Stage.Name
                    }
                }
                Stage.Name -> NameScreen(client.problem, tried.ifBlank { Kept.get(NICK).orEmpty() }) { nick -> client.problem = null; connect(nick) }
                is Stage.Away -> Centered {
                    Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(12.dp)) {
                        Words(s.why)
                        Action("Join again", { connect("") }, primary = true)
                    }
                }
                Stage.In -> Lounge(host, client, deck)
            }
            if (reconnecting && stage is Stage.In) {
                // A note over the page (NEUE-UI §6.13): held paper, the words in Medium, no inverted block.
                Box(Modifier.align(Alignment.TopCenter).padding(top = 56.dp).holdOver().padding(horizontal = 16.dp, vertical = 8.dp)) {
                    // Asked again at each try: a seat is kept no longer than so.
                    Words(remember(tries) { away.returning(Duels.now()) }, medium = true)
                }
            }
        }
        }
    }
}

@Composable
private fun Lounge(host: GuestHost, client: LoungeClient, deck: HeldDeck) {
    var screen by remember { mutableStateOf(Screen.LOBBY) }
    val seated = client.seated
    val room = client.room
    // Into the table when a duel is on at your room; back to the lobby when you leave it.
    LaunchedEffect(seated?.room, room?.playing) { if (seated?.room == null || room?.playing != true) { if (screen == Screen.TABLE) screen = Screen.LOBBY } else if (screen == Screen.LOBBY) screen = Screen.TABLE }
    host.onTable = screen == Screen.TABLE
    LaunchedEffect(host.onTable) { holdTableKeys(host.onTable) }
    val keys = remember { TableKeys(host, ::keyAgain) }
    // Which field has the keyboard (the log's box, the Spotlight's): the duel's keys leave it the letters and Enter.
    val textFocus = remember { TextFocus() }
    val focus = remember { FocusRequester() }
    // The keys reach the table once it is drawn, not while it is still on its way.
    val tableDrawn = screen == Screen.TABLE && host.duel.shown != null
    // And again whenever no field has them: the Spotlight and the log's box let go of them as they close.
    val typing = host.duel.spotlight != null || host.duel.spotlightTyping || textFocus.any
    LaunchedEffect(tableDrawn, typing) {
        if (tableDrawn && !typing) {
            // Two frames on: the table is laid out only as the page is measured, and a box closing lets go of the keys after this. The
            // browser's own focus went with the field it typed into, and is put back on what is drawn.
            repeat(2) { withFrameNanos { } }
            runCatching { focus.requestFocus() }
            pageHasKeys()
        }
    }
    LaunchedEffect(host.notice) { if (host.notice != null) { delay(if (host.notice == SeatAway.WORDS) 12_000L else 6_000L); host.notice = null } }
    LaunchedEffect(host.duel.problem) { host.duel.problem?.let { host.notice = it; host.duel.problem = null } }

    BoxWithConstraints(Modifier.fillMaxSize()) {
        val touch = coarsePointer
        val form = FormFactor.of(maxWidth.value, maxHeight.value, touch)
        CompositionLocalProvider(LocalTouchFirst provides touch, LocalPhone provides form.isPhone, LocalTextFocus provides textFocus) {
            Column(Modifier.fillMaxSize()) {
                val phone = form.isPhone
                Row(Modifier.fillMaxWidth().height(48.dp).padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    // A phone keeps the row for the name and the pages; the watcher's sight gets a row of its own.
                    if (!phone) Label("The Lounge")
                    Words(client.member?.nick.orEmpty(), quiet = true, maxLines = 1)
                    Box(Modifier.weight(1f))
                    if (screen == Screen.TABLE && !phone) {
                        Words(room?.name.orEmpty(), quiet = true, maxLines = 1)
                        WatchSight(client)
                        LoungeAiHears(client)
                        ConcedeButton(host.duel)
                    }
                    Choice.row(screen, listOfNotNull(Screen.LOBBY, Screen.DECKS, Screen.TABLE.takeIf { room?.playing == true }), {
                        when (it) { Screen.LOBBY -> "Lobby"; Screen.DECKS -> "Decks"; Screen.TABLE -> "Table" }
                    }, { screen = it })
                }
                if (screen == Screen.TABLE && phone && (client.watching || client.asksAi || host.duel.canConcede)) {
                    Row(Modifier.fillMaxWidth().height(40.dp).padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                        WatchSight(client)
                        LoungeAiHears(client)
                        Box(Modifier.weight(1f))
                        ConcedeButton(host.duel)
                    }
                }
                Box(Modifier.weight(1f).fillMaxWidth()) {
                    when (screen) {
                        Screen.LOBBY -> LoungeLobby(client, Modifier.fillMaxSize(), onDecks = { screen = Screen.DECKS }, onTable = { screen = Screen.TABLE },
                            cardOf = { id -> host.cards.byId(CardId(id)) })
                        Screen.DECKS -> DecksPage(client, host.cards, deck, Modifier.fillMaxSize())
                        Screen.TABLE -> {
                            val game = host.duel.shown
                            if (game == null) Centered { Working("Waiting for the table…") }
                            else Box(
                                Modifier.fillMaxSize().focusRequester(focus).focusable()
                                    .onPreviewKeyEvent { e -> keys.onKey(e, textFocused = host.duel.spotlightTyping || textFocus.any, overlayOpen = host.openMenu != null) },
                            ) {
                                RoomTableArea(host, host.duel, game, form)
                            }
                        }
                    }
                }
            }
            MenuLayer(host.openMenu) { host.openMenu = null }
            host.notice?.let { n ->
                Box(Modifier.align(Alignment.BottomCenter).padding(16.dp).holdOver().padding(horizontal = 16.dp, vertical = 8.dp)) {
                    Words(n, medium = true)
                }
            }
        }
    }
}

/** Watching, with the whole table sent: which hands to show is the watcher's own choice. */
private val LoungeClient.watching: Boolean
    get() = seated?.let { it.seat == null && !it.publicOnly } == true && tableNet != null

/** A player at a room where Ai is on: what they type to it goes to everyone, or to them alone. */

/** What a watcher sees of the table they are sent whole. */
@Composable
private fun WatchSight(client: LoungeClient) {
    val net = client.tableNet ?: return
    // Kept in this browser: the next duel watched starts as this one was left.
    LaunchedEffect(net) { Kept.get(SIGHT)?.let { k -> SIGHTS.firstOrNull { sightName(it) == k } }?.let { net.watchSight = it } }
    if (client.watching) Choice.row(net.watchSight, SIGHTS, ::sightName, { net.watchSight = it; Kept.put(SIGHT, sightName(it)) })
}

private val SIGHTS = listOf(setOf(0, 1), setOf(0), setOf(1), setOf(Viewer.PUBLIC))
private fun sightName(s: Set<Int>) = when (s) {
    setOf(0, 1) -> "Both hands"
    setOf(0) -> "Seat 1's"
    setOf(1) -> "Seat 2's"
    else -> "Neither"
}

@Composable
private fun Centered(content: @Composable () -> Unit) {
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { content() }
}

/** What the door says where kai has set none. */
private const val NO_PASSCODE = "The Lounge has no passcode set"

@Composable
private fun PasscodeScreen(why: String?, onIn: () -> Unit) {
    var code by remember { mutableStateOf("") }
    var problem by remember { mutableStateOf(why) }
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { focus.requestFocus() } }
    val scope = rememberCoroutineScope()
    fun enter() {
        scope.launch {
            val (status, text) = runCatching { ask("/api/enter", "POST", """{"passcode":${JsonPrimitive(code)}}""") }
                .onFailure { println("[lounge] enter: $it") }
                .getOrDefault(0 to "kai's computer did not answer")
            if (status == 204) onIn() else {
                val page = text.trimStart().startsWith("<")
                if (status == 403 && !page) {
                    // Dots nobody can read, which the next try was added to. Any other answer said no to nothing, and they stay.
                    code = ""
                    problem = text.ifBlank { "That is not the passcode" }
                } else {
                    // The door itself gives one reason of this kind; the rest are of whatever stands before it, and no words for a friend.
                    val none = text != NO_PASSCODE && (status == 0 || status >= 500 || text.isBlank() || page)
                    problem = if (none) "kai's computer did not answer" else text
                }
            }
        }
    }
    Centered {
        Column(Modifier.widthIn(max = 360.dp).padding(24.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Title("The Lounge")
            Words("kai's duel tables. Type the passcode kai gave you.", quiet = true)
            Field(code, { code = it }, Modifier.fillMaxWidth(), placeholder = "Passcode", focusRequester = focus, onSubmit = ::enter, secret = true)
            problem?.let { Words(it, medium = true) }
            Action("Come in", ::enter, Modifier.flushStart(), primary = true, enabled = code.isNotBlank(), reason = "Type the passcode first")
        }
    }
}

@Composable
private fun NameScreen(problem: String?, kept: String, onName: (String) -> Unit) {
    var nick by remember { mutableStateOf(kept) }
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { focus.requestFocus() } }
    Centered {
        Column(Modifier.widthIn(max = 360.dp).padding(24.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Title("Your name here")
            Words("What the others see at the table. Letters, digits and spaces, up to twenty.", quiet = true)
            Field(nick, { nick = it.take(20) }, Modifier.fillMaxWidth(), placeholder = "Nickname", focusRequester = focus, onSubmit = { if (nick.isNotBlank()) onName(nick) })
            problem?.let { Words(it, medium = true) }
            Action("Join", { onName(nick) }, Modifier.flushStart(), primary = true, enabled = nick.isNotBlank(), reason = "Type a name first")
        }
    }
}

/** The pool from kai's computer: every card, its art addressed to this page's origin. */
private suspend fun loadCards(host: GuestHost) {
    if (host.cards.size > 0) return
    val (status, text) = runCatching { ask("/cards.json") }.getOrDefault(0 to "")
    if (status != 200) return
    val cards = runCatching { GuestHost.JSON.decodeFromString(ListSerializer(Card.serializer()), text) }.getOrDefault(emptyList())
    host.usePool(cards)
}

/** How long a dropped page keeps trying (a seat is held this long, `LoungeRules.HOLD_MS`), and its pauses. */
/** How often a page that gave up still knocks: every quarter of a minute, for an hour. */
private const val KNOCKS = 240
private const val KNOCKING = ". This page keeps trying."
private val RECONNECT_FOR_MS = LoungeRules.HOLD_MS
private val RECONNECT_STEPS_MS = listOf(1_000L, 2_000L, 4_000L, 8_000L, 15_000L)

private const val TOKEN = "lounge.token"
private const val NICK = "lounge.nick"
private const val SIGHT = "lounge.sight"
