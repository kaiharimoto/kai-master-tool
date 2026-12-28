package com.kaiharimoto.neue.lounge

import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeAddress
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeAuth
import com.kaiharimoto.mastertool.core.duel.lounge.LoungePrefs
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeCodec
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeProbe
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeWire
import com.kaiharimoto.mastertool.core.duel.lounge.PasscodeGate
import com.kaiharimoto.mastertool.core.duel.net.DuelHost
import com.kaiharimoto.mastertool.core.duel.net.Wire
import com.kaiharimoto.mastertool.core.duel.record.DuelResult
import java.net.ServerSocket
import java.net.Socket
import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import java.net.http.WebSocket
import java.nio.file.Files
import java.util.concurrent.CompletionStage
import java.util.concurrent.CountDownLatch
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlin.test.AfterTest
import kotlinx.coroutines.CoroutineScope
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertTrue
import kotlin.test.fail

/**
 * The Lounge end to end over real sockets (`docs/LOUNGE.md`): the passcode, the cookie, the WebSocket's checks, and two
 * friends dueling at a room while a third watches — each sent only what they may see.
 */
class LoungeServerTest {
    private val dir = Files.createTempDirectory("lounge").toFile()
    private val kept = mutableListOf<Pair<String, DuelGame>>()
    private val recorded = java.util.concurrent.CopyOnWriteArrayList<DuelResult>()
    private val host = LoungeHost(dir, catalog = { DuelCatalog.NONE }, keep = { name, g -> kept += name to g }, record = { recorded += it }, endStands = 200)
    private val port = ServerSocket(0).use { it.localPort }
    @Volatile private var passcode: String? = "labrynth-night"
    @Volatile private var unreadable = false
    private var pool = listOf(card(900_000_001))
    /** The pictures asked of their maker, and the most at one moment. */
    private val asked = java.util.concurrent.CopyOnWriteArrayList<Int>()
    private val at = AtomicInteger()
    private val most = AtomicInteger()
    private val server = LoungeServer(
        host,
        passcodeHash = { if (unreadable) Result.failure(java.io.IOException("locked")) else Result.success(passcode?.let { LoungeAuth.hash(it, ByteArray(16) { i -> i.toByte() }, iterations = 1_000) }) },
        pool = { pool },
        original = { null },
        artCache = dir.resolve("art"),
        page = { path -> if (path == "index.html") "<!doctype html><title>The Lounge</title>".encodeToByteArray() else null },
        door = "door-test",
        fetch = { id ->
            most.accumulateAndGet(at.incrementAndGet(), ::maxOf)
            asked.add(id)
            Thread.sleep(30)
            at.decrementAndGet()
            byteArrayOf(1, 2, 3)
        },
    ).also { it.start(port, lan = false) }
    private val http = HttpClient.newHttpClient()
    private val base = "http://127.0.0.1:$port"

    @AfterTest
    fun close() {
        server.stop()
    }

    private fun enter(code: String, visitor: String? = null): HttpResponse<String> = http.send(
        HttpRequest.newBuilder(URI("$base/api/enter")).POST(HttpRequest.BodyPublishers.ofString("""{"passcode":"$code"}"""))
            .apply { visitor?.let { header(LoungeAddress.HEADER, it) } }
            .build(),
        HttpResponse.BodyHandlers.ofString(),
    )

    /** A friend's socket: what it hears, queued. */
    private inner class Friend(cookie: String?, origin: String? = base, at: Int = port, path: String = "/ws") {
        val heard = LinkedBlockingQueue<LoungeWire>()
        val closed = LinkedBlockingQueue<Int>()
        val ws: WebSocket = http.newWebSocketBuilder().apply {
            cookie?.let { header("Cookie", it) }
            origin?.let { header("Origin", it) }
        }.buildAsync(URI("ws://127.0.0.1:$at$path"), object : WebSocket.Listener {
            private val buffer = StringBuilder()
            override fun onText(webSocket: WebSocket, data: CharSequence, last: Boolean): CompletionStage<*>? {
                buffer.append(data)
                if (last) {
                    LoungeCodec.decode(buffer.toString())?.let(heard::add)
                    buffer.setLength(0)
                }
                webSocket.request(1)
                return null
            }
            override fun onClose(webSocket: WebSocket, statusCode: Int, reason: String): CompletionStage<*>? {
                closed.add(statusCode)
                return null
            }
        }).get(5, TimeUnit.SECONDS)

        fun say(w: LoungeWire) {
            ws.sendText(LoungeCodec.encode(w), true).get(5, TimeUnit.SECONDS)
        }

        /** The next message of type [T], skipping the others. */
        inline fun <reified T : LoungeWire> next(where: (T) -> Boolean = { true }): T {
            val until = System.currentTimeMillis() + 10_000
            while (System.currentTimeMillis() < until) {
                val w = heard.poll(200, TimeUnit.MILLISECONDS) ?: continue
                if (w is T && where(w)) return w
            }
            fail("no ${T::class.simpleName} came")
        }
    }

    private fun cookie(): String {
        val r = enter(passcode!!)
        assertEquals(204, r.statusCode())
        return r.headers().firstValue("Set-Cookie").get().substringBefore(';')
    }

    /** A picture is asked of its maker for a card of the pool's alone, one at a time, and once however many want it. */
    @Test
    fun aPictureIsFetchedForACardOfThePoolsAloneAndOneAtATime() {
        val cookie = cookie()
        pool = List(4) { card(900_000_001 + it) }
        val ids = pool.map { it.id.value }
        fun wants(path: String, cookie: String? = null) = http.sendAsync(
            HttpRequest.newBuilder(URI("$base$path")).apply { cookie?.let { header("Cookie", it) } }.build(), HttpResponse.BodyHandlers.ofByteArray(),
        )
        assertEquals(401, wants("/art/s/${ids[0]}.jpg").get().statusCode())
        for (other in listOf(1, 2, Int.MAX_VALUE)) assertEquals(404, wants("/art/s/$other.jpg", cookie).get().statusCode())
        val all = List(5) { ids }.flatten().map { wants("/art/s/$it.jpg", cookie) }
        for (r in all) assertEquals(200 to 3, r.get().let { it.statusCode() to it.body().size })
        assertEquals(ids.sorted(), asked.sorted())
        assertEquals(1, most.get())
        // Kept, it is asked for no more.
        assertEquals(200, wants("/art/s/${ids[0]}.jpg", cookie).get().statusCode())
        assertEquals(ids.size, asked.size)
    }

    private fun deck(card: Int) = "#main\n" + List(40) { card }.joinToString("\n") + "\n#extra\n!side\n"

    /** A Mapper run fills the app's pool of threads but for one, and a goldfish beside it all of them: nobody at a table was heard until one ended. */
    @Test
    fun theDoorAnswersWhateverElseTheAppWorksOut() {
        val ash = Friend(cookie())
        ash.say(LoungeWire.Hi(nick = "Ash"))
        ash.next<LoungeWire.Welcome>()
        val cores = Runtime.getRuntime().availableProcessors()
        val stop = AtomicBoolean()
        val busy = CountDownLatch(maxOf(2, cores))
        val pool = CoroutineScope(Dispatchers.Default)
        repeat(2 * maxOf(2, cores)) { pool.launch { busy.countDown(); while (!stop.get()) Thread.onSpinWait() } }
        try {
            assertTrue(busy.await(10, TimeUnit.SECONDS))
            repeat(5) { ash.say(LoungeWire.Beat); ash.next<LoungeWire.Beat>() }
            assertEquals(204, enter(passcode!!).statusCode(), "and somebody new comes in")
        } finally {
            stop.set(true)
        }
    }

    @Test
    fun thePasscodeLetsInAndGuessesWait() {
        assertEquals(403, enter("not-it").statusCode())
        val c = cookie()
        assertTrue(c.startsWith("lounge="))
        // Five wrong tries are free; the sixth makes the address wait.
        // A right one clears the count; then six wrong tries make the address wait, even for the right one.
        repeat(6) { enter("wrong-$it") }
        assertEquals(429, enter(passcode!!).statusCode())
    }

    @Test
    fun noMoreIsReadOfAPasscodeThanOneCouldBe() {
        fun send(body: HttpRequest.BodyPublisher) = http.send(HttpRequest.newBuilder(URI("$base/api/enter")).POST(body).build(), HttpResponse.BodyHandlers.ofString()).statusCode()
        val room = """{"passcode":"$passcode"}"""
        assertEquals(204, send(HttpRequest.BodyPublishers.ofString(room + " ".repeat(1024 - room.length))), "to the byte")
        assertEquals(413, send(HttpRequest.BodyPublishers.ofString(room + " ".repeat(1025 - room.length))))
        // One said to be a gigabyte is answered when a line of it has come, never waited for whole.
        java.net.Socket("127.0.0.1", port).use { socket ->
            socket.soTimeout = 10_000
            val head = "POST /api/enter HTTP/1.1\r\nHost: 127.0.0.1:$port\r\nContent-Length: ${1024 * 1024 * 1024}\r\n\r\n"
            socket.getOutputStream().apply { write((head + " ".repeat(2048)).encodeToByteArray()); flush() }
            assertTrue("413" in socket.getInputStream().bufferedReader().readLine(), "answered at once")
        }
        // None of it counted as a wrong guess, and the door still answers.
        assertEquals(204, enter(passcode!!).statusCode())
    }

    @Test
    fun aPasscodeThatCannotBeReadForAMomentPutsNobodyOut() {
        val ash = Friend(cookie())
        ash.say(LoungeWire.Hi(nick = "Ash"))
        ash.next<LoungeWire.Welcome>()
        unreadable = true
        repeat(3) { ash.say(LoungeWire.Decks); ash.next<LoungeWire.DeckList>() }
        assertEquals(403, enter("not-it").statusCode(), "and the door still asks for the one it knew")
        unreadable = false
        ash.say(LoungeWire.Decks)
        ash.next<LoungeWire.DeckList>()
        // None at all is another matter.
        passcode = null
        runCatching { ash.say(LoungeWire.Decks) }
        assertNotNull(ash.closed.poll(5, TimeUnit.SECONDS))
        assertEquals(503, enter("labrynth-night").statusCode())
    }

    @Test
    fun aNewPasscodeIsAskedOfEveryone() {
        fun known(cookie: String) = http.send(HttpRequest.newBuilder(URI("$base/api/me")).header("Cookie", cookie).build(), HttpResponse.BodyHandlers.discarding()).statusCode()
        val c = cookie()
        val ash = Friend(c)
        ash.say(LoungeWire.Hi(nick = "Ash"))
        ash.next<LoungeWire.Welcome>()
        assertEquals(204, known(c))
        passcode = "another-night"
        assertEquals(401, known(c), "the cookie was for the old one")
        // Closed at the next word either way, whichever comes first.
        runCatching { ash.say(LoungeWire.Decks) }
        assertNotNull(ash.closed.poll(5, TimeUnit.SECONDS), "and so was the socket it opened")
        assertEquals(204, known(cookie()))
    }

    /** The app closed and opened again knows nobody: a page that comes back is told so by the code its own test goes by. */
    @Test
    fun aDoorOpenedAnewAsksForThePasscodeAgain() {
        val c = cookie()
        server.stop()
        server.start(port, lan = false)
        val back = Friend(c)
        val me = http.send(HttpRequest.newBuilder(URI("$base/api/me")).header("Cookie", c).build(), HttpResponse.BodyHandlers.discarding()).statusCode()
        assertTrue(LoungeAuth.asksAgain(assertNotNull(back.closed.poll(5, TimeUnit.SECONDS)), me))
        Friend(cookie()).run { say(LoungeWire.Hi(nick = "Ash")); next<LoungeWire.Welcome>() }
    }

    /**
     * The page of an app before this one knows no other word than the door's own: let go of without one, it said that the connection
     * had closed, however often it was told to join again.
     */
    @Test
    fun aPageOfBeforeThatIsNotKnownIsToldToReload() {
        val before = Friend(cookie = null)
        assertTrue("Reload" in before.next<LoungeWire.Rejected>().reason)
        assertEquals(LoungeAuth.NOT_LET_IN, before.closed.poll(5, TimeUnit.SECONDS))
        // One that asks for the passcode itself is told by the code alone, and so is another site's, which is told nothing.
        for (friend in listOf(Friend(cookie = null, path = "/ws?${LoungeAuth.ASKS}"), Friend(cookie(), origin = "https://evil.example"))) {
            assertEquals(LoungeAuth.NOT_LET_IN, friend.closed.poll(5, TimeUnit.SECONDS))
            assertTrue(friend.heard.isEmpty())
        }
    }

    @Test
    fun aFreshAddressForEveryGuessBuysNoFreshGuesses() {
        // This test's socket is this computer's, as cloudflared's is, so the header is believed: every guess names a new
        // visitor with five free tries of its own. Every visitor together has thirty wrong ones a window, then all wait.
        val codes = (0 until PasscodeGate.FAILURES + 10).map { i -> enter("wrong-$i", visitor = "203.0.113.${i + 1}").statusCode() }
        assertEquals(List(PasscodeGate.FAILURES) { 403 }, codes.take(PasscodeGate.FAILURES))
        assertTrue(codes.drop(PasscodeGate.FAILURES).all { it == 429 }, "$codes")
        // Even the right passcode from yet another address waits it out, and is told how long.
        val r = enter(passcode!!, visitor = "198.51.100.9")
        assertEquals(429, r.statusCode())
        assertTrue(r.headers().firstValue("Retry-After").get().toLong() in 1..PasscodeGate.WINDOW_MS / 1000, r.headers().toString())
    }

    @Test
    fun aDeckTooLargeForTheTableIsNotKeptAndTheCheckSaysWhy() {
        val ash = Friend(cookie())
        ash.say(LoungeWire.Hi(nick = "Ash"))
        ash.next<LoungeWire.Welcome>()
        val flood = "#main\n" + List(DuelHost.MAX_MAIN + 1) { 1001 }.joinToString("\n") + "\n#extra\n!side\n"
        ash.say(LoungeWire.DeckSave(null, "Flood", flood))
        assertTrue("too large" in ash.next<LoungeWire.Refused>().reason)
        ash.say(LoungeWire.Check(flood))
        assertTrue(ash.next<LoungeWire.Checked>().issues.any { "too large" in it })
        ash.say(LoungeWire.Decks)
        assertTrue(ash.next<LoungeWire.DeckList>().decks.isEmpty())
    }

    @Test
    fun aSocketWithoutTheCookieOrFromAnotherSiteIsTurnedAway() {
        val noCookie = Friend(cookie = null)
        assertNotNull(noCookie.closed.poll(5, TimeUnit.SECONDS), "closed without the cookie")
        val elsewhere = Friend(cookie(), origin = "https://evil.example")
        assertNotNull(elsewhere.closed.poll(5, TimeUnit.SECONDS), "closed from another site")
    }

    @Test
    fun twoFriendsDuelAtARoomWhileAThirdWatches() {
        val ash = Friend(cookie())
        ash.say(LoungeWire.Hi(nick = "Ash"))
        val ashId = ash.next<LoungeWire.Welcome>().you
        val mira = Friend(cookie())
        mira.say(LoungeWire.Hi(nick = "Mira"))
        mira.next<LoungeWire.Welcome>()
        val kim = Friend(cookie())
        kim.say(LoungeWire.Hi(nick = "Kim"))
        kim.next<LoungeWire.Welcome>()

        ash.say(LoungeWire.Create("Locals"))
        val room = ash.next<LoungeWire.State> { it.lounge.rooms.isNotEmpty() }.lounge.rooms.single().id
        mira.say(LoungeWire.Enter(room))
        kim.say(LoungeWire.Enter(room))
        ash.say(LoungeWire.Sit(0))
        mira.say(LoungeWire.Sit(1))
        assertEquals(0, ash.next<LoungeWire.Seated> { it.seat != null }.seat)
        assertEquals(1, mira.next<LoungeWire.Seated> { it.seat != null }.seat)
        assertEquals(null, kim.next<LoungeWire.Seated> { it.room == room }.seat)

        // Each brings a deck kept on kai's computer, and gets ready with it: the duel deals.
        ash.say(LoungeWire.DeckSave(null, "Ash's", deck(1001)))
        val ashDeck = ash.next<LoungeWire.Deck>().id
        mira.say(LoungeWire.DeckSave(null, "Mira's", deck(2002)))
        val miraDeck = mira.next<LoungeWire.Deck>().id
        ash.say(LoungeWire.Ready(ashDeck))
        mira.say(LoungeWire.Ready(miraDeck))

        fun update(f: Friend, where: (Wire.Update) -> Boolean) = f.next<LoungeWire.Table> { (it.wire as? Wire.Update)?.let(where) == true }.wire as Wire.Update
        // Dealt, and no hand looked at before the opening roll is decided — its owner's either (1.0.93).
        val dealt = update(kim) { u -> u.view.seats.all { s -> s.hand.isNotEmpty() } }.view
        assertTrue(dealt.seats.all { s -> s.hand.all { it.code == null } })
        // Each throws their own dice (the values are kai's computer's), until one wins and chooses to go first.
        var winner: Int? = null
        var tiedAt = 0
        while (winner == null) {
            ash.say(LoungeWire.Table(Wire.Intent(1, listOf(DuelAction.OpeningRoll(0)))))
            mira.say(LoungeWire.Table(Wire.Intent(1, listOf(DuelAction.OpeningRoll(1)))))
            val o = update(kim) { u -> u.view.opening?.let { it.winner != null || (it.tied && it.round > tiedAt) } == true }.view.opening!!
            winner = o.winner
            tiedAt = o.round
        }
        (if (winner == 0) ash else mira).say(LoungeWire.Table(Wire.Intent(2, listOf(DuelAction.GoFirst(winner, first = true)))))
        fun update(f: Friend) = update(f) { u -> u.view.opening?.first != null && u.view.seats.all { s -> s.hand.isNotEmpty() } }
        val ashView = update(ash).view
        val miraView = update(mira).view
        val kimView = update(kim).view
        // Each sees their own hand and not the other's; the watcher sees both.
        assertTrue(ashView.seats[0].hand.all { it.code == 1001 } && ashView.seats[1].hand.all { it.code == null })
        assertTrue(miraView.seats[1].hand.all { it.code == 2002 } && miraView.seats[0].hand.all { it.code == null })
        assertTrue(kimView.seats[0].hand.all { it.code == 1001 } && kimView.seats[1].hand.all { it.code == 2002 })

        // Ash sends a card from the hand to the GY: everyone hears it.
        val card = ashView.seats[0].hand.first().ref
        ash.say(LoungeWire.Table(Wire.Intent(1, listOf(DuelAction.Move(card, Place.Pile(0, PileKind.GY))))))
        val seen = mira.next<LoungeWire.Table> { (it.wire as? Wire.Update)?.view?.seats?.get(0)?.gy?.isNotEmpty() == true }.wire as Wire.Update
        assertEquals(1001, seen.view.seats[0].gy.single().code)
        // A watcher's move is refused; so is Mira naming Ash's hand.
        kim.say(LoungeWire.Table(Wire.Intent(1, listOf(DuelAction.Draw(0)))))
        assertTrue("Sit down" in (kim.next<LoungeWire.Table> { it.wire is Wire.Refused }.wire as Wire.Refused).reason)
        mira.say(LoungeWire.Table(Wire.Intent(2, listOf(DuelAction.Move(ashView.seats[0].hand.last().ref, Place.Pile(1, PileKind.HAND))))))
        mira.next<LoungeWire.Table> { it.wire is Wire.Refused }

        // Ash ends it: kept as a replay on kai's computer, the seats ready to choose again.
        ash.say(LoungeWire.End)
        val after = ash.next<LoungeWire.State> { s -> s.lounge.rooms.single().let { !it.playing && it.seats.none { seat -> seat.ready } } }
        assertEquals(ashId, after.lounge.rooms.single().seats[0].member)
        val until = System.currentTimeMillis() + 5_000
        while (kept.isEmpty() && System.currentTimeMillis() < until) Thread.sleep(50)
        assertEquals(1, kept.size)
    }

    @Test
    fun aFriendComesBackUnderTheirTokenWithTheirDecks() {
        val ash = Friend(cookie())
        ash.say(LoungeWire.Hi(nick = "Ash"))
        val welcome = ash.next<LoungeWire.Welcome>()
        ash.say(LoungeWire.DeckSave(null, "Kept", deck(1001)))
        ash.next<LoungeWire.Deck>()
        ash.ws.sendClose(WebSocket.NORMAL_CLOSURE, "bye").get(5, TimeUnit.SECONDS)
        val again = Friend(cookie())
        again.say(LoungeWire.Hi(nick = "", token = welcome.token))
        assertEquals(welcome.you, again.next<LoungeWire.Welcome>().you)
        again.say(LoungeWire.Decks)
        assertEquals(listOf("Kept"), again.next<LoungeWire.DeckList>().decks.map { it.name })
    }

    @Test
    fun thePageIsServedAndNothingElseIs() {
        val page = http.send(HttpRequest.newBuilder(URI("$base/")).build(), HttpResponse.BodyHandlers.ofString())
        assertEquals(200, page.statusCode())
        assertTrue("The Lounge" in page.body())
        val walk = http.send(HttpRequest.newBuilder(URI("$base/..%2F..%2Fetc%2Fpasswd")).build(), HttpResponse.BodyHandlers.ofString())
        assertEquals(404, walk.statusCode())
        val cards = http.send(HttpRequest.newBuilder(URI("$base/cards.json")).build(), HttpResponse.BodyHandlers.ofString())
        assertEquals(401, cards.statusCode())
    }

    private fun card(id: Int) = Card(CardId(id), "Paper Lantern $id", "Normal Monster", "normal", "Made up.")

    /** B881: a browser that has every card asks by their tag, and is sent them again only when they are others. */
    @Test
    fun theCardsAreSentOnceAndThenAnsweredUnchanged() {
        val cookie = cookie()
        fun cards(tag: String?) = http.send(
            HttpRequest.newBuilder(URI("$base/cards.json")).header("Cookie", cookie).apply { tag?.let { header("If-None-Match", it) } }.build(),
            HttpResponse.BodyHandlers.ofByteArray(),
        )
        val first = cards(null)
        val tag = first.headers().firstValue("ETag").get()
        assertEquals(200 to "gzip", first.statusCode() to first.headers().firstValue("Content-Encoding").get())
        assertTrue("Paper Lantern 900000001" in java.util.zip.GZIPInputStream(first.body().inputStream()).readBytes().decodeToString())
        val again = cards(tag)
        assertEquals(304 to 0, again.statusCode() to again.body().size)
        assertEquals(tag, again.headers().firstValue("ETag").get())
        // A tunnel may say the tag weakly, or among others; one that only looks like it is another.
        for ((asks, status) in listOf("W/$tag" to 304, "\"x\", W/$tag" to 304, "*" to 304, "X/$tag" to 200)) assertEquals(status, cards(asks).statusCode(), asks)
        pool = pool + card(900_000_002)
        val other = cards(tag)
        assertEquals(200, other.statusCode())
        assertTrue(other.headers().firstValue("ETag").get() != tag)
    }

    /** Ash and Mira seated at a room with their decks, Kim watching, the duel dealt and the opening roll decided. */
    private inner class Dealt {
        val ash = Friend(cookie())
        val ashWelcome: LoungeWire.Welcome
        val mira = Friend(cookie())
        val kim = Friend(cookie())
        val room: String

        init {
            ash.say(LoungeWire.Hi(nick = "Ash"))
            ashWelcome = ash.next()
            mira.say(LoungeWire.Hi(nick = "Mira"))
            mira.next<LoungeWire.Welcome>()
            kim.say(LoungeWire.Hi(nick = "Kim"))
            kim.next<LoungeWire.Welcome>()
            ash.say(LoungeWire.Create("Locals"))
            room = ash.next<LoungeWire.State> { it.lounge.rooms.isNotEmpty() }.lounge.rooms.single().id
            mira.say(LoungeWire.Enter(room))
            kim.say(LoungeWire.Enter(room))
            ash.say(LoungeWire.Sit(0))
            mira.say(LoungeWire.Sit(1))
            ash.next<LoungeWire.Seated> { it.seat != null }
            mira.next<LoungeWire.Seated> { it.seat != null }
            kim.next<LoungeWire.Seated> { it.room == room }
            ash.say(LoungeWire.DeckSave(null, "Ash's", deck(1001)))
            val ashDeck = ash.next<LoungeWire.Deck>().id
            mira.say(LoungeWire.DeckSave(null, "Mira's", deck(2002)))
            val miraDeck = mira.next<LoungeWire.Deck>().id
            ash.say(LoungeWire.Ready(ashDeck))
            mira.say(LoungeWire.Ready(miraDeck))
            // Dealt before anyone throws: two sockets, so Ash's throw could otherwise beat Mira's Ready to the table.
            update(kim) { u -> u.view.seats.all { s -> s.hand.isNotEmpty() } }
            var winner: Int? = null
            var tiedAt = 0
            while (winner == null) {
                ash.say(LoungeWire.Table(Wire.Intent(1, listOf(DuelAction.OpeningRoll(0)))))
                mira.say(LoungeWire.Table(Wire.Intent(1, listOf(DuelAction.OpeningRoll(1)))))
                // A tie stands until the next throw: only a tie of a later round than the last is a new one.
                val o = update(kim) { u -> u.view.opening?.let { it.winner != null || (it.tied && it.round > tiedAt) } == true }.view.opening!!
                winner = o.winner
                tiedAt = o.round
            }
            (if (winner == 0) ash else mira).say(LoungeWire.Table(Wire.Intent(2, listOf(DuelAction.GoFirst(winner, first = true)))))
            update(kim) { u -> u.view.opening?.first != null }
        }

        fun update(f: Friend, where: (Wire.Update) -> Boolean) = f.next<LoungeWire.Table> { (it.wire as? Wire.Update)?.let(where) == true }.wire as Wire.Update
    }

    @Test
    fun aFriendWhoseSocketDropsMidDuelComesBackToTheirSeatAndTheWholeLog() {
        val d = Dealt()
        val hand = d.update(d.ash) { u -> u.view.opening?.first != null && u.view.seats[0].hand.isNotEmpty() }.view.seats[0].hand
        d.ash.say(LoungeWire.Table(Wire.Intent(10, listOf(DuelAction.Move(hand.first().ref, Place.Pile(0, PileKind.GY))))))
        d.update(d.mira) { u -> u.view.seats[0].gy.isNotEmpty() }
        // The socket drops (a train's tunnel, a laptop's lid): the seat is held, and the room is told.
        d.ash.ws.abort()
        d.mira.next<LoungeWire.State> { s -> s.lounge.members.any { it.nick == "Ash" && !it.online } }
        // The page knocks again with its token: the same member, the same seat, and the duel from its first line.
        val back = Friend(cookie())
        back.say(LoungeWire.Hi(nick = "", token = d.ashWelcome.token))
        assertEquals(d.ashWelcome.you, back.next<LoungeWire.Welcome>().you)
        assertEquals(0, back.next<LoungeWire.Seated> { it.room == d.room }.seat)
        val whole = d.update(back) { u -> u.view.seats[0].gy.isNotEmpty() }
        assertEquals(1001, whole.view.seats[0].gy.single().code)
        assertTrue(whole.view.seats[0].hand.all { it.code == 1001 })
        assertTrue(whole.lines.isNotEmpty(), "the whole log, not only what changed while away")
    }

    @Test
    fun aWatchersWordsReachTheRoomAndSomeoneComingInReadsWhatWasSaid() {
        val d = Dealt()
        d.kim.say(LoungeWire.Say("Nice opener"))
        val heard = d.ash.next<LoungeWire.Said> { it.nick == "Kim" }
        assertEquals("Nice opener", heard.text)
        assertEquals(d.room, heard.room)
        assertTrue(heard.at > 0)
        // Someone who comes in afterwards is handed what was said here lately.
        val rin = Friend(cookie())
        rin.say(LoungeWire.Hi(nick = "Rin"))
        rin.next<LoungeWire.Welcome>()
        rin.say(LoungeWire.Enter(d.room))
        val chat = rin.next<LoungeWire.Chat> { it.room == d.room }
        assertTrue(chat.lines.any { it.nick == "Kim" && it.text == "Nice opener" })
    }

    /** A page on a slow line: it reads one message, and then nothing until it [reads] on. */
    private inner class Slow(at: Int, cookie: String = cookie()) : WebSocket.Listener {
        val lines = LinkedBlockingQueue<Int>()
        val ended = CountDownLatch(1)
        private val buffer = StringBuilder()
        @Volatile private var reads = false
        val ws: WebSocket = http.newWebSocketBuilder().header("Cookie", cookie).header("Origin", "http://127.0.0.1:$at")
            .buildAsync(URI("ws://127.0.0.1:$at/ws"), this).get(5, TimeUnit.SECONDS)

        override fun onText(webSocket: WebSocket, data: CharSequence, last: Boolean): CompletionStage<*>? {
            buffer.append(data)
            if (last) {
                (LoungeCodec.decode(buffer.toString()) as? LoungeWire.Said)?.let { lines.add(it.text.substringBefore(' ').toInt()) }
                buffer.setLength(0)
            }
            if (reads) webSocket.request(1)
            return null
        }
        override fun onClose(webSocket: WebSocket, statusCode: Int, reason: String): CompletionStage<*>? { ended.countDown(); return null }
        override fun onError(webSocket: WebSocket, error: Throwable) = ended.countDown()

        fun reads() { reads = true; ws.request(1) }
    }

    /** Lines of kai's in the lobby, each with its number, as fast as they can be said. */
    private fun saysMany(lines: Int) = runBlocking(Dispatchers.Main) {
        val kai = host.open(out = {}, close = {})
        host.hostJoin(kai, "kai")
        repeat(lines) { kai.hear(LoungeWire.Say("$it " + "a long line ".repeat(30))) }
    }

    /** It held the window for two seconds with a friend there (B986). */
    @Test
    fun theLoungeClosesWithoutHoldingTheWindow() {
        val at = ServerSocket(0).use { it.localPort }
        val hash = LoungeAuth.hash(passcode!!, ByteArray(16) { it.toByte() }, iterations = 1_000)
        assertEquals(null, LoungeDoor.open(host, LoungePrefs(port = at), { Result.success(hash) }, { emptyList() }, { null }, dir.resolve("art")))
        fun knocks() = http.send(
            HttpRequest.newBuilder(URI("http://127.0.0.1:$at/api/enter")).POST(HttpRequest.BodyPublishers.ofString("""{"passcode":"$passcode"}""")).build(),
            HttpResponse.BodyHandlers.ofString(),
        ).headers().firstValue("Set-Cookie").get().substringBefore(';')
        val ash = Friend(knocks(), "http://127.0.0.1:$at", at)
        ash.say(LoungeWire.Hi(nick = "Ash"))
        ash.next<LoungeWire.Welcome>()
        val ran = AtomicInteger()
        var longest = 0L
        runBlocking(Dispatchers.Main) {
            host.shutdown()
            val closes = launch(start = CoroutineStart.UNDISPATCHED) { LoungeDoor.close() }
            // Said after the goodbye, it is heard by nobody.
            ash.ws.sendText(LoungeCodec.encode(LoungeWire.Hi(nick = "Ash")), true)
            var last = System.nanoTime()
            while (closes.isActive) {
                delay(10)
                longest = maxOf(longest, (System.nanoTime() - last) / 1_000_000).also { last = System.nanoTime() }
                ran.incrementAndGet()
            }
        }
        assertEquals("kai closed the Lounge", ash.next<LoungeWire.Rejected>().reason)
        assertEquals(emptyList(), host.lounge.members, "nobody is in it again")
        assertTrue(ran.get() > 0 && longest < 1_000, "the window went on ${ran.get()} times, and waited $longest ms at most")
        assertFailsWith<java.net.ConnectException>("closed, once it says so") { Socket("127.0.0.1", at).close() }
    }

    @Test
    fun aFriendOnASlowLineMissesNothing() {
        val ash = Slow(port)
        ash.ws.sendText(LoungeCodec.encode(LoungeWire.Hi(nick = "Ash")), true).get(5, TimeUnit.SECONDS)
        Thread.sleep(500)
        saysMany(20_000)
        ash.reads()
        repeat(20_000) { assertEquals(it, ash.lines.poll(10, TimeUnit.SECONDS), "every line, in its order") }
    }

    @Test
    fun aPageTooFarBehindIsLetGoOfAndKnownToBe() {
        val at = ServerSocket(0).use { it.localPort }
        val small = LoungeServer(
            host, { Result.success(LoungeAuth.hash(passcode!!, ByteArray(16) { i -> i.toByte() }, iterations = 1_000)) }, { emptyList() }, { null },
            dir.resolve("art"), { null }, behind = 100_000,
        )
        small.start(at, lan = false)
        try {
            val r = http.send(
                HttpRequest.newBuilder(URI("http://127.0.0.1:$at/api/enter")).POST(HttpRequest.BodyPublishers.ofString("""{"passcode":"$passcode"}""")).build(),
                HttpResponse.BodyHandlers.ofString(),
            )
            val ash = Slow(at, r.headers().firstValue("Set-Cookie").get().substringBefore(';'))
            ash.ws.sendText(LoungeCodec.encode(LoungeWire.Hi(nick = "Ash")), true).get(5, TimeUnit.SECONDS)
            Thread.sleep(500)
            saysMany(20_000)
            val until = System.currentTimeMillis() + 10_000
            while (host.lounge.members.any { it.nick == "Ash" && it.online } && System.currentTimeMillis() < until) Thread.sleep(50)
            assertEquals(listOf(false), host.lounge.members.filter { it.nick == "Ash" }.map { it.online }, "gone, and known to be")
            // It hears of it once it reads on, and so comes back.
            ash.reads()
            assertTrue(ash.ended.await(10, TimeUnit.SECONDS), "told that the line is over")
        } finally {
            small.stop()
        }
    }

    @Test
    fun aDuelEndedIsRecordedOnceAsTheLounges() {
        val d = Dealt()
        // Mira concedes the duel: the table ends it, and the record is kept with the nicknames as the seats' names.
        d.mira.say(LoungeWire.Table(Wire.Intent(10, listOf(DuelAction.Concede(1)))))
        val until = System.currentTimeMillis() + 5_000
        while (recorded.isEmpty() && System.currentTimeMillis() < until) Thread.sleep(50)
        d.ash.say(LoungeWire.End)
        d.ash.next<LoungeWire.State> { s -> s.lounge.rooms.single().let { !it.playing } }
        Thread.sleep(200)
        val r = recorded.single()
        assertEquals(DuelResult.LOUNGE, r.kind)
        assertEquals(0, r.winner)
        assertEquals(listOf("Ash", "Mira"), r.seats.map { it.name })
    }

    @Test
    fun theAddressCheckIsAnsweredWithoutThePasscode() {
        val r = http.send(HttpRequest.newBuilder(URI("$base${LoungeProbe.PATH}?n=abc123")).build(), HttpResponse.BodyHandlers.ofString())
        assertEquals(200, r.statusCode())
        assertEquals(LoungeProbe.Verdict.OK, LoungeProbe.read(r.statusCode(), r.body(), null, "abc123", "door-test", port, "here").verdict)
        // Another computer's door would answer with its own id.
        assertEquals(LoungeProbe.Verdict.FAIL, LoungeProbe.read(r.statusCode(), r.body(), null, "abc123", "door-other", port, "here").verdict)
        // Asked too often from one address, it says so.
        val codes = (0 until 25).map { http.send(HttpRequest.newBuilder(URI("$base${LoungeProbe.PATH}?n=x")).build(), HttpResponse.BodyHandlers.discarding()).statusCode() }
        assertTrue(429 in codes)
    }
}
