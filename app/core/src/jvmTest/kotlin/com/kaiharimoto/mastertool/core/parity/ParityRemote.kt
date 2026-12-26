package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.ai.crew.Schedule
import com.kaiharimoto.mastertool.core.ai.remote.Approval
import com.kaiharimoto.mastertool.core.ai.remote.ApprovalKeyPlan
import com.kaiharimoto.mastertool.core.ai.remote.DoorThrottle
import com.kaiharimoto.mastertool.core.ai.remote.Nonces
import com.kaiharimoto.mastertool.core.ai.remote.RemoteApproval
import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevice
import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevices
import com.kaiharimoto.mastertool.core.ai.remote.RemoteFeed
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMail
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessage
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessages
import com.kaiharimoto.mastertool.core.ai.remote.RemoteNotices
import com.kaiharimoto.mastertool.core.ai.remote.RemotePairing
import com.kaiharimoto.mastertool.core.ai.remote.SignatureCheck
import com.kaiharimoto.mastertool.core.ai.remote.Slots
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmFeed
import com.kaiharimoto.mastertool.core.duel.lounge.Lockout
import com.kaiharimoto.mastertool.core.duel.lounge.Lockouts
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeAuth
import com.kaiharimoto.mastertool.core.parity.ParitySwarm.element
import com.kaiharimoto.mastertool.core.parity.ParitySwarm.held
import com.kaiharimoto.mastertool.core.parity.ParitySwarm.list
import com.kaiharimoto.mastertool.core.parity.ParitySwarm.pick
import com.kaiharimoto.mastertool.core.parity.ParitySwarm.small
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.put
import java.util.Base64

/*
 * R6.5b, the phone remote: `remote-messages` (what a phone may send, what it signs, and what the desk checks), `remote-mail`
 * (its letters through sync), `remote-feed` (what it is shown), `remote-door` (its pairing and its places), and `lounge-auth`
 * (the Lounge's passcode, whose HMAC pairing uses). Every phone, key, code and passcode is made up: a "key" here is a few
 * letters, and a "signature" the hash of it with what was signed, since the real check is the platform's.
 */
internal object ParityRemote {
    private val strs = ParityAiCourse::strs
    private val opt = ParityAiCourse::opt

    /** Stands in for the platform's signature: the hash of the key and what is signed. */
    private fun sign(key: String, data: ByteArray): String = Base64.getEncoder().encodeToString(ParityJson.sha256(key.encodeToByteArray() + data).encodeToByteArray())
    private val check = SignatureCheck { key, data, sig -> Base64.getEncoder().encodeToString(sig) == sign(key.decodeToString(), data) }

    // ---- remote-messages -------------------------------------------------------------------------------------------------

    private val messages: List<String> = listOf(
        RemoteMessage.Answer("chat-1", "t1", "yes", print = "p"), RemoteMessage.Answer("chat-1", "t1", "yes"), RemoteMessage.Answer("chat/1", "t1", "yes", print = "p"), RemoteMessage.Answer("chat-1", "t1", "no"), RemoteMessage.Answer("chat-1", "t1", "assume"), RemoteMessage.Answer("c", "t", "maybe"),
        RemoteMessage.Stop("chat-1"), RemoteMessage.Stop("chat/1", "t1"),
        RemoteMessage.Start("study", " Look at the lines. ", 30, deck = "d1", deckName = " Made up "), RemoteMessage.Start("study", "Look.", 30, insideOnly = true), RemoteMessage.Start("gone", "x", 30), RemoteMessage.Start("study", " ", 0), RemoteMessage.Start("study", "x", 0), RemoteMessage.Start("study", "x", 1_441), RemoteMessage.Start("study", "x", 1_440),
        RemoteMessage.Review("chat-1", "3", true, print = "p"), RemoteMessage.Review("chat-1", "3", false, print = "p"), RemoteMessage.Review("chat-1", "0", true, print = "p"), RemoteMessage.Review("chat-1", "x", true), RemoteMessage.Review("chat-1", "+3", true), RemoteMessage.Review("chat-1", "3", true, print = "a/b"),
        RemoteMessage.Feedback("chat-1", "3", "good", print = "p"), RemoteMessage.Feedback("chat-1", "3", "not_good", print = "p"), RemoteMessage.Feedback("chat-1", "3", "not_now"), RemoteMessage.Feedback("chat-1", "-3", "good", print = "p"), RemoteMessage.Feedback("chat-1", "3", "great", print = "p"),
        RemoteMessage.Schedule("s1", "pause"), RemoteMessage.Schedule("s1", "resume", "p"), RemoteMessage.Schedule("s1", "confirm", "p"), RemoteMessage.Schedule("s1", "run"), RemoteMessage.Schedule("s/1", "pause"),
        RemoteMessage.SwarmReverse("c1", 3, "undo", " Wrong. ", "p", sampled = true), RemoteMessage.SwarmReverse("c1", 3, "keep", print = "p"), RemoteMessage.SwarmReverse("c1", 3, "agree", print = "p"), RemoteMessage.SwarmReverse("c1", 0, "keep", print = "p"), RemoteMessage.SwarmReverse("c1", 3, "drop"), RemoteMessage.SwarmReverse("c1", 3, "keep"),
        RemoteMessage.SwarmReverse("c1", 3, "keep", "w".repeat(600), "p"), RemoteMessage.SwarmReverse("c1", 3, "keep", "w".repeat(601), "p"),
        RemoteMessage.SwarmReverseBatch("c1", listOf(3, 4), "undo", "No.", "p", sampled = listOf(4)), RemoteMessage.SwarmReverseBatch("c1", (1..20).toList(), "keep", print = "p"), RemoteMessage.SwarmReverseBatch("c1", (1..21).toList(), "keep", print = "p"), RemoteMessage.SwarmReverseBatch("c1", emptyList(), "keep", print = "p"),
        RemoteMessage.SwarmReverseBatch("c1", listOf(3, 3), "keep", print = "p"), RemoteMessage.SwarmReverseBatch("c1", listOf(3, -1), "keep", print = "p"), RemoteMessage.SwarmReverseBatch("c1", listOf(3), "agree", print = "p"), RemoteMessage.SwarmReverseBatch("c1", listOf(3), "keep"), RemoteMessage.SwarmReverseBatch("c1", listOf(3), "keep", "w".repeat(601), "p"),
        RemoteMessage.SwarmSteer("c1", "d1", "lines", "WRONG", " It does not. ", "p"), RemoteMessage.SwarmSteer("c1", "d1", "t".repeat(200), "DEEPER", print = "p"), RemoteMessage.SwarmSteer("c1", "d1", "t".repeat(201), "DEEPER", print = "p"), RemoteMessage.SwarmSteer("c1", "d1", " ", "ENOUGH", print = "p"), RemoteMessage.SwarmSteer("c1", "d1", "x", "wrong", print = "p"),
        RemoteMessage.SwarmSteer("c1", "d1", "x", "QUESTION", "w".repeat(2_000), "p"), RemoteMessage.SwarmSteer("c1", "d1", "x", "PRIORITY", "w".repeat(2_001), "p"), RemoteMessage.SwarmSteer("c1", "d1", "x", "PRIORITY"),
        RemoteMessage.SwarmRoute("c1", "nightly / cheap", "p"), RemoteMessage.SwarmRoute("c1", "o".repeat(61), "p"), RemoteMessage.SwarmRoute("c1", " ", "p"), RemoteMessage.SwarmRoute("c1", "o".repeat(60)),
        RemoteMessage.SwarmClass("c1", "own-play", "pause", "p"), RemoteMessage.SwarmClass("c1", "own-play", "resume", "p"), RemoteMessage.SwarmClass("c1", "own-play", "stop", "p"), RemoteMessage.SwarmClass("c1", "c".repeat(70), "pause"),
        RemoteMessage.SwarmStart("c1", print = "p"), RemoteMessage.SwarmStart("c1", "pause", "p"), RemoteMessage.SwarmStart("c1", "stop"), RemoteMessage.SwarmStart("c1", "", "p"), RemoteMessage.SwarmStart("c1", "\u00dfx", "p", Approval("n", 5, "s")),
    ).map(RemoteMessages::encode) + listOf(
        RemoteMessage.Start("study", "Look.", 1, deck = "d1", deckName = " "), RemoteMessage.Start("study", "Look.", 30, deckName = "n".repeat(81)), RemoteMessage.Review("chat-1", "1", true, print = "p"), RemoteMessage.Review("chat-1", "1", true, print = " "), RemoteMessage.Review("chat-1", "1", true, print = "p/q"),
        RemoteMessage.SwarmReverse("c1", 1, "keep", print = "p"), RemoteMessage.SwarmReverseBatch("c1", listOf(3, 0), "keep", print = "p"), RemoteMessage.SwarmReverseBatch("c1", listOf(3, 1), "keep", "w".repeat(600), "p"), RemoteMessage.SwarmReverseBatch("c1", listOf(3), "keep", "w".repeat(601), "p"),
    ).map(RemoteMessages::encode)

    private val odd = listOf(
        """{"type":""}""", """{"type":"stop","conversation":"${"c".repeat(7_967)}"}""", """{"type":"stop","conversation":"${"c".repeat(7_968)}"}""",
        "", "{}", "[]", "{torn", """{"type":"later-kind","x":1}""", """{"type":"answer"}""", """{"conversation":"c","question":"q","reply":"no","type":"answer"}""", """{"type":"stop","conversation":"c","type":"stop"}""", """{"type":"Stop","conversation":"c"}""", """{"type" : "swarm-start","campaign":"c1","print":"p","new":[1]}""",
        """{"type":"start","profile":"study","brief":"x","minutes":"30"}""", """{"type":"swarm-reverse","campaign":"c1","n":3,"to":"undo","why":"no","print":"p"}""", """{"type":"stop","conversation":"${"c".repeat(8_000)}"}""", """{"type":7,"conversation":"c"}""",
    )

    private fun ParityAiCourse.Cases.message(t: String) {
        val m = RemoteMessages.decode(t)
        val asked = listOf("", " ", " Allow it? ", "Allow it", "a".repeat(1_700))
        ask("message", { put("text", t); put("asked", strs(asked)) }, list(m?.let(RemoteMessages::encode), RemoteMessages.unreadable(t), m?.let { listOf(RemoteMessages.words(it), asked.map { a -> RemoteMessages.words(m, "Ada", a) }, RemoteMessages.approves(it), RemoteMessages.ambiguity(it), RemoteMessages.shape(it, setOf("study", "look/only"))) }))
    }

    private fun bytes(n: Int) = { size: Int -> ByteArray(size) { (n * 31 + it * 7).toByte() } }
    private fun nonce(n: Int): String = Base64.getUrlEncoder().withoutPadding().encodeToString(bytes(n)(16))
    private fun with(m: RemoteMessage, a: Approval?): RemoteMessage = when (m) {
        is RemoteMessage.Answer -> m.copy(approval = a); is RemoteMessage.Stop -> m; is RemoteMessage.Start -> m.copy(approval = a); is RemoteMessage.Review -> m.copy(approval = a); is RemoteMessage.Schedule -> m.copy(approval = a); is RemoteMessage.Feedback -> m.copy(approval = a)
        is RemoteMessage.SwarmReverse -> m.copy(approval = a); is RemoteMessage.SwarmReverseBatch -> m.copy(approval = a); is RemoteMessage.SwarmSteer -> m.copy(approval = a); is RemoteMessage.SwarmRoute -> m.copy(approval = a); is RemoteMessage.SwarmClass -> m.copy(approval = a); is RemoteMessage.SwarmStart -> m.copy(approval = a)
    }

    private fun signed(t: String, n: Int, at: Long, key: String = "key"): String {
        val m = RemoteMessages.decode(t)!!
        val (kind, id) = RemoteMessages.approves(m) ?: return t
        return RemoteMessages.encode(with(m, Approval(nonce(n), at, sign(key, RemoteApproval.signed(kind, id, nonce(n), at)))))
    }

    /** What a desk is asked in turn: nonces issued, spent and gone, and messages that spend them. */
    private fun ParityAiCourse.Cases.desk(steps: List<List<Any?>>) {
        val nonces = Nonces(1_000)
        ask("desk", { put("steps", element(steps)) }, element(steps.map { s ->
            when (s[0]) {
                "issue" -> nonces.issue(s[1] as String, s[2] as Long, bytes(s[3] as Int))
                "take" -> nonces.consume(s[1] as String, s[2] as String, s[3] as Long)
                "gone" -> { nonces.drop(s[1] as String); "" }
                "revoked" -> { nonces.dropAll(s[1] as String); "" }
                else -> RemoteMessages.refusal(RemoteMessages.decode(s[1] as String)!!, s[2] as String, "key".encodeToByteArray(), setOf("study"), nonces, s[3] as Long, check)
            }
        }))
    }

    private fun device(name: String, print: String, at: Long = 5) = RemoteDevice(name, print, "a2V5", at)
    private fun devices(xs: List<RemoteDevice>) = strs(xs.map { small.encodeToString(RemoteDevice.serializer(), it) })

    private fun messages(): ParityLane {
        val c = ParityAiCourse.Cases()
        for (t in messages + odd + ParityStir.documents("remote messages", messages + odd)) c.message(t)
        val review = messages[15]
        for ((i, t) in messages.withIndex()) if (RemoteMessages.shape(RemoteMessages.decode(t)!!, setOf("study")) == null) c.desk(listOf(listOf("issue", "ph#1", 100L, i), listOf("say", signed(t, i, 120), "ph#1", 200L), listOf("say", signed(t, i, 120), "ph#1", 200L)))
        c.desk(listOf(listOf("issue", "ph#1", 100L, 1), listOf("say", review, "ph#1", 200L), listOf("say", signed(review, 1, 100), "ph#2", 200L), listOf("say", signed(review, 2, 100), "ph#1", 200L), listOf("say", signed(review, 1, 100), "ph#1", 1_100L), listOf("issue", "ph#1", 100L, 1), listOf("say", signed(review, 1, 100), "ph#1", 1_099L)))
        for ((at, now) in listOf(0L to 120_000L, 0L to 120_001L, 120_000L to 0L, 120_001L to 0L)) c.desk(listOf(listOf("issue", "ph", now, 1), listOf("say", signed(review, 1, at), "ph", now)))
        c.desk(listOf(listOf("issue", "ph", 0L, 1), listOf("say", signed(review, 1, 0, "other"), "ph", 5L), listOf("issue", "ph", 0L, 1), listOf("say", signed(review, 1, 0).replace("\"signature\":\"", "\"signature\":\"*"), "ph", 5L), listOf("issue", "ph", 0L, 1), listOf("say", signed(messages[16], 1, 0).replace("\"keep\":false", "\"keep\":true"), "ph", 5L)))
        c.desk(listOf(listOf("say", signed(review, 1, 0).replace("\"nonce\":\"", "\"nonce\":\"\\n"), "ph", 5L), listOf("say", signed(messages[8], 3, 0).replace("\"study\"", "\"st\\rudy\""), "ph", 5L)))
        // Eight alive at most, the oldest gone first; one spent is spent, and gone with its connection, its phone or its time.
        c.desk((1..10).map { listOf("issue", "ph#1", it.toLong(), it) } + listOf(1, 2, 3, 10, 10).map { listOf("take", "ph#1", nonce(it), 20L) })
        c.desk(listOf(listOf("issue", "ph#1", 0L, 1), listOf("issue", "ph#2", 0L, 2), listOf("issue", "ph", 0L, 3), listOf("issue", "phone", 0L, 4), listOf("gone", "ph#1"), listOf("take", "ph#1", nonce(1), 5L), listOf("take", "ph#2", nonce(2), 999L), listOf("issue", "ph#2", 0L, 2), listOf("take", "ph#2", nonce(2), 1_000L), listOf("issue", "ph#2", 0L, 5), listOf("revoked", "ph"), listOf("take", "ph#2", nonce(5), 5L), listOf("take", "ph", nonce(3), 5L), listOf("take", "phone", nonce(4), 5L)))
        val r = SplitMix(70)
        fun scripted(s: SplitMix) {
            var now = 0L
            c.desk(List(s.between(5, 25)) {
                now += s.below(400)
                val who = s.pick(listOf("ph#1", "ph#2", "ph", "other#1"))
                when (s.below(8)) { 0, 1, 2 -> listOf("issue", who, now, s.below(9)); 3, 4 -> listOf("take", who, nonce(s.below(9)), now); 5 -> listOf(s.pick(listOf("gone", "revoked")), s.pick(listOf("ph", "ph#1", "other"))); else -> listOf("say", signed(review, s.below(9), now - s.below(3)), who, now) }
            })
        }
        repeat(30) { scripted(r) }
        ParityStir.made("remote desk") { _, s -> scripted(s); listOf(Unit) }
        val open = RemoteMessage.Start("study", "x", 5, deck = "d1")
        for (d in listOf("d1", "", "d2")) c.ask("deck", { put("open", d) }, opt(RemoteMessages.deckRefusal(open, d)))
        val q = RemoteFeed.Question("chat-1", "t1", "Ai", "Allow it?", "All of it.")
        val change = RemoteFeed.Change("chat-1", "3", "worker t1", "playbook:d1", "Added a line", "+1")
        c.ask("prints", {}, list(RemoteMessages.print(q), RemoteMessages.print(change), RemoteMessages.print(change.copy(outside = true)), RemoteMessages.notAsShown(RemoteMessage.Answer("chat-1", "t1", "yes", print = RemoteMessages.print(q)), q), RemoteMessages.notAsShown(RemoteMessage.Answer("chat-1", "t1", "yes", print = "x"), q), RemoteMessages.notAsShown(RemoteMessage.Answer("chat-1", "t1", "no"), q)))
        for ((k, id, n, at) in listOf(listOf("start", "a/b", "n", 5L), listOf("a\nb", "x", "n", 0L), listOf("a", "x\r", "n", 0L), listOf("a", "x", "\n", 0L), listOf("a", "\u00e9", "", -1L))) c.ask("signed", { put("parts", strs(listOf(k as String, id as String, n as String))); put("at", at as Long) }, JsonPrimitive(runCatching { RemoteApproval.signed(k as String, id as String, n as String, at as Long).decodeToString() }.getOrDefault("no")))

        val kept = listOf("""[{"name":"Ada's phone","fingerprint":"ab","approvalKey":"a2V5","pairedAt":5,"later":1}]""", """[{"name":"x"}]""", "[]", "", "{}")
        for (t in listOf<String?>(null) + kept + ParityStir.documents("remote devices", kept)) c.ask("devices", { put("text", opt(t)) }, JsonPrimitive(RemoteDevices.write(RemoteDevices.read(t))))
        val ten = (0..9).map { device("Phone $it", "a$it") }
        for (xs in listOf(emptyList(), ten.take(2), ten.take(9), ten)) for (d in listOf(device(" New \n", "ff"), device("  ", "a1"), device("n".repeat(41), "A1"))) c.ask("pin", { put("list", devices(xs)); put("one", devices(listOf(d))) }, list(RemoteDevices.pin(xs, d)?.let(RemoteDevices::write), RemoteDevices.write(RemoteDevices.revoke(xs, d.fingerprint)), RemoteDevices.of(xs, d.fingerprint)?.name))
        for (d in listOf(null, ten[0])) for (ok in listOf(true, false)) for (why in listOf("", " ", "no pin")) c.ask("log-line", { put("name", opt(d?.name)); put("ok", ok); put("why", why) }, JsonPrimitive(RemoteDevices.logLine(d, ok, why)))
        c.ask("words", {}, strs(listOf(RemoteMessages.UNKNOWN_KIND, RemoteDevices.PATH, Nonces.connection("ph", 7)) + RemoteMessages.REPLIES + RemoteMessages.SCHEDULE_OPS + RemoteMessages.SWARM_TO + RemoteMessages.STEER_MARKS + RemoteMessages.CLASS_OPS + RemoteMessages.CAMPAIGN_OPS))
        c.ask("values", {}, list(listOf(RemoteMessages.ASSUME, RemoteMessages.INSIDE_ONLY), listOf(RemoteMessages.SWARM_BATCH, RemoteMessages.MOST, RemoteDevices.MOST, Nonces.MOST), listOf(Nonces.TTL_MS, RemoteApproval.SKEW_MS)))
        return ParityLane("remote-messages", "com.kaiharimoto.mastertool.core.ai.remote.RemoteMessage, RemoteMessages, RemoteApproval, Nonces, RemoteDevices", c.all)
    }

    // ---- remote-mail -----------------------------------------------------------------------------------------------------

    private const val PHONE = "0123456789ABCDEF0123456789abcdef0123456789abcdef0123456789abcdef"

    private fun letter(phone: String, seq: Long, at: Long, message: String, key: String = "key", v: Int = 1) = RemoteMail.Letter(v, phone, seq, at, message, sign(key, RemoteMail.signed(phone, seq, at, message)))

    private fun ParityAiCourse.Cases.mail(letters: List<RemoteMail.Letter>, paired: List<RemoteDevice>, seen: Map<String, Long>, now: Long) {
        val (judged, next) = RemoteMail.judge(letters, paired, seen, setOf("study"), now, check)
        ask("judge", { put("letters", strs(letters.map(RemoteMail::write))); put("devices", devices(paired)); put("seen", RemoteMail.writeSeen(seen)); put("now", now) }, list(judged.map { listOf(it.letter.phone, it.letter.seq, it.message?.let(RemoteMessages::encode), it.refusal) }, RemoteMail.writeSeen(next)))
    }

    private fun mail(): ParityLane {
        val c = ParityAiCourse.Cases()
        for (p in listOf(PHONE, "", "xyz", "ab", "\u0130AB")) c.ask("paths", { put("phone", p) }, strs(listOf(RemoteMail.folder(p), RemoteMail.path(p, 7), RemoteMail.replies(p))))
        val names = listOf("3.json", "1.json", "02.json", "+4.json", "0.json", "-1.json", "x.json", "10.json", "2.json", "2.JSON", "5.json.json", "9223372036854775807.json", "9223372036854775808.json", "\u0663.json", ".json", "")
        for (xs in listOf(names, emptyList(), (40 downTo 1).map { "$it.json" })) for (after in listOf(0L, 2L, -5L)) c.ask("to-read", { put("names", strs(xs)); put("after", after) }, strs(RemoteMail.toRead(xs, after)))
        val stop = messages[6]
        val files = listOf(RemoteMail.write(letter("ab", 3, 5, stop)), """{"phone":"ab","seq":3,"at":5,"message":"m","signature":"s","v":2,"new":1}""", """{"phone":"ab"}""", "", "[]", """{"phone":"ab","seq":3,"at":5,"message":"${"m".repeat(16_000)}","signature":"s"}""")
        for (t in listOf<String?>(null) + files + ParityStir.documents("remote letters", files.take(3))) c.ask("letter", { put("text", opt(t)) }, opt(RemoteMail.read(t)?.let(RemoteMail::write)))
        for (n in listOf(15_942, 15_943)) """{"phone":"ab","seq":3,"at":5,"message":"${"m".repeat(n)}","signature":"s"}""".let { t -> c.ask("letter", { put("text", t) }, opt(RemoteMail.read(t)?.let(RemoteMail::write))) }
        val sealed = listOf("""{"payload":"p","cert":"c","sig":" "}""", """{"payload":"p","cert":"c","sig":"s"}""", """{"v":2,"payload":" ","cert":"c","sig":"s","x":1}""", """{"payload":"","cert":"c","sig":"s"}""", """{"payload":"p","cert":" ","sig":"s"}""", """{"payload":"p","cert":"c","sig":""}""", """{"crews":[]}""", "")
        for (t in listOf<String?>(null) + sealed + ParityStir.documents("remote seals", sealed)) c.ask("sealed", { put("text", opt(t)) }, opt(RemoteMail.readSealed(t)?.let(RemoteMail::writeSealed)))
        c.ask("bytes", {}, strs(listOf(RemoteMail.sealedBytes("mail/desk/feed.json", "p\u00e9"), RemoteMail.signed("ab", -3, 5, "m\nn")).map { it.decodeToString() } + RemoteMail.FEED + RemoteMail.SEEN + RemoteMail.SEQ + "${RemoteMail.LETTER_BYTES}"))
        val replies = """[{"seq":1,"at":2,"done":true,"said":"Stopped."},{"seq":2,"at":3,"done":false,"said":"No.","x":1}]"""
        val many = small.encodeToString(ListSerializer(RemoteMail.Reply.serializer()), (1L..32L).map { RemoteMail.Reply(it, it, true, "ok") })
        for (t in listOf<String?>(null, replies, many, "{}", "") + ParityStir.documents("remote replies", listOf(replies))) c.ask("replies", { put("text", opt(t)) }, JsonPrimitive(RemoteMail.writeReplies(RemoteMail.readReplies(t))))
        val seenTexts = listOf("""{"ab":3,"cd":"4"}""", """{"ab":3,"ab":5}""", """{"ab":null}""", "{}", "", "[]")
        for (t in listOf<String?>(null) + seenTexts + ParityStir.documents("remote seen", seenTexts)) c.ask("seen", { put("text", opt(t)) }, JsonPrimitive(RemoteMail.writeSeen(RemoteMail.readSeen(t))))

        val paired = listOf(device("Ada's phone", "ab"), device("Bo's phone", "cd").copy(approvalKey = "Ym8="), device("No key", "ef").copy(approvalKey = "?"))
        val day = 86_400_000L
        val now = 10 * day
        val some = listOf(
            letter("ab", 1, now, stop).copy(signature = ""),             letter("ab", 5, now, stop), letter("ab", 4, now, messages[7]), letter("ab", 4, now, stop), letter("ab", 6, now, stop, "forged"), letter("ab", 7, now, "{}"), letter("ab", 8, now - 3 * day, stop), letter("ab", 9, now - 3 * day - 1, stop), letter("ab", 10, now + 120_000, stop), letter("ab", 11, now + 120_001, stop), letter("ab", 12, now, stop, v = 2),
            letter("ab", 13, now, messages[5]), letter("ab", 13, now, stop), letter("ab", 14, now, messages[8]), letter("cd", 1, now, stop, "bo"), letter("cd", 2, now, stop), letter("ef", 1, now, stop), letter("gone", 1, now, stop), letter("AB", 1, now, stop), letter("ab", 15, now, stop).copy(signature = "*"), letter("ab", 16, now, stop).copy(message = messages[7]),
        )
        c.mail(some, paired, emptyMap(), now); c.mail(some.reversed(), paired, mapOf("cd" to 1, "ab" to 4), now); c.mail(emptyList(), paired, mapOf("ab" to 4), now); c.mail(some, emptyList(), emptyMap(), now)
        c.mail((40L downTo 1L).map { letter("ab", it, now, stop) }, paired, emptyMap(), now)
        fun made(s: SplitMix) = c.mail(List(s.below(12)) { letter(s.pick(listOf("ab", "ab", "cd", "gone")), s.between(-1, 9).toLong(), now + s.between(-2, 2) * 90_000L - (if (s.below(6) == 0) 3 * day else 0), s.pick(messages + odd.take(6)), s.pick(listOf("key", "key", "bo"))) }, paired, if (s.below(2) == 0) emptyMap() else mapOf("ab" to 3), now)
        val r = SplitMix(71)
        repeat(40) { made(r) }
        ParityStir.made("remote mail") { _, s -> made(s); listOf(Unit) }
        // What stands is left alone where the next says the same, and for how long while a campaign runs (B1190).
        val at = 1_000_000L
        val runs = SwarmFeed(at, listOf(SwarmFeed.CampaignCard("c1", "Study", "d1", "running", spend = "Today: $1")))
        val fed = listOf(RemoteFeed(), RemoteFeed(deck = "d1"), RemoteFeed(swarm = SwarmFeed(at)), RemoteFeed(swarm = SwarmFeed(at + 60_000)), RemoteFeed(swarm = runs), RemoteFeed(swarm = runs.copy(at = at + 60_000)), RemoteFeed(swarm = runs.copy(campaigns = runs.campaigns.map { it.copy(state = "paused") }))).map(RemoteFeed::encode)
        val hour = RemoteMail.HOUR_MS
        for (was in fed + null + "" + """{"later":1}""") for (next in fed + "") for (t in listOf(at - 1, at, at + hour - 1, at + hour)) c.ask("stands", { put("was", opt(was)); put("next", next); put("now", t) }, JsonPrimitive(RemoteMail.feedStands(was, next, t)))
        // How far the work has come is no news of its own: any other word is.
        val task = RemoteFeed.Task("t1", "worker", "running", "Reading")
        val going = RemoteFeed(crews = listOf(RemoteFeed.Crew("s1", "A study", listOf(task, task.copy(id = "t2")))), swarm = runs)
        fun tasks(change: (RemoteFeed.Task) -> RemoteFeed.Task) = going.copy(crews = going.crews.map { it.copy(tasks = it.tasks.map(change)) })
        fun card(change: (SwarmFeed.CampaignCard) -> SwarmFeed.CampaignCard) = going.copy(swarm = runs.copy(campaigns = runs.campaigns.map(change)))
        val on = listOf(
            going, tasks { it.copy(progress = "Writing") }, tasks { it.copy(state = "done") }, tasks { it.copy(report = "Done.") }, going.copy(crews = going.crews.map { it.copy(over = true) }),
            card { it.copy(running = 1) }, card { it.copy(queued = 1) }, card { it.copy(spend = "Today: $2") }, card { it.copy(providers = "p") }, card { it.copy(waiting = 1) }, card { it.copy(held = 1) }, card { it.copy(state = "paused") },
            going.copy(questions = listOf(RemoteFeed.Question("s1", "q1", "worker", "May it?", ""))), going.copy(swarm = null),
        ).map(RemoteFeed::encode)
        for (was in listOf(on[0], on[1], null, "")) for (next in on + "") for (t in listOf(at, at + hour)) c.ask("rests", { put("was", opt(was)); put("next", next); put("now", t) }, JsonPrimitive(RemoteMail.feedRests(was, next, t)))
        c.ask("values", {}, list(RemoteMail.MAX_AGE_MS, RemoteMail.MOST, RemoteMail.HOUR_MS))
        return ParityLane("remote-mail", "com.kaiharimoto.mastertool.core.ai.remote.RemoteMail", c.all)
    }

    // ---- remote-feed -----------------------------------------------------------------------------------------------------

    private val schedule = Schedule(id = "s1", brief = "Study the made-up deck.", profile = RunProfile(name = "study"), everyMinutes = 60, desk = "desk-1")
    private val swarm = SwarmFeed(
        5, listOf(SwarmFeed.CampaignCard("c1", "Study", "d1", "running", 1, 2, listOf(3), 4, 5, "Today: $1 of your $150 line", "m on a: answering", mapOf("kept" to 2), "p", listOf(SwarmFeed.Target("lines", "the deck's lines")), "Waiting for you: 20 drafts to review")),
        listOf(SwarmFeed.Row("c1", 3, "Line: A", "kept", "the advisor (m)", "line", listOf("It runs."), 4, outside = true, sameModel = true, why = "w", at = 9, cls = "own-play", print = "p", standing = 4, standingOutcome = "undone")),
        listOf(SwarmFeed.DraftStatus("c1", "u1", "Line: A", "held", 3, "One")), listOf(SwarmFeed.ClassCard("own-play", "the deck's own play", true, "p", "c1")), listOf("nightly"),
    )
    private val feeds = listOf(
        """{"crews":[]}""", """{"crews":[],"swarm":{"at":5,"campaigns":[{"id":"c1","name":"L","deck":"d1","state":"running","spot":[3]}],"journal":[{"campaign":"c1","n":3,"title":"Line: A","outcome":"kept","by":"the advisor (g)","print":"p"}]}}""",
        """{"crews":[{"conversation":"chat-1","title":"T","tasks":[{"id":"t1","role":"scout","state":"running"}]}],"questions":[{"conversation":"chat-1","id":"q1","who":"Ai","title":"Allow it?","detail":""}],"schedules":[{"id":"s1","brief":"b","rhythm":"each day","paused":false,"runsHere":true}],"profiles":["study"]}""",
        RemoteFeed.encode(RemoteFeed(
            listOf(RemoteFeed.Crew("chat-1", "t".repeat(130), (1..32).map { RemoteFeed.Task("t$it", "scout", "done", "p".repeat(if (it == 1) 210 else 3), if (it == 2) "r".repeat(610) else "") }, true, "Its budget is spent.")),
            listOf(RemoteFeed.Question("chat-1", "q1", "Ai", "Allow it?", "All of it.", "p")), listOf(RemoteFeed.Sched("s1", "b", "each hour", false, true, "p", schedule)), listOf(RemoteFeed.Profile("study", 30)), listOf(RemoteFeed.Change("chat-1", "3", "worker", "guide:d1", "Added", "+1", true, "p")), "wss://made.up/remote", "d1", "Made up", swarm,
        )),
        "{}", "", "[]",
    )

    private fun feedOf(k: Int): RemoteFeed {
        val at = RemoteFeed.ITEM_MOST
        val long = { n: Int -> "w".repeat(n) }
        return RemoteFeed(
            List(if (k and 1 == 0) 2 else 32) { RemoteFeed.Crew("chat-$it", long(119 + it % 3), listOf(RemoteFeed.Task("t1", "scout", "done", long(199 + it % 3), long(599 + it % 3)))) },
            listOf(at - 5, at - 4).map { RemoteFeed.Question("chat-1", "q$it", "who ", "Title", long(it - 4), "p") } + RemoteFeed.Question("chat-1", "q", long(50), long(170), long(at), "p"),
            listOf(1, 1_700, at).map { RemoteFeed.Sched("s$it", long(it), "each hour", false, true, "p", schedule.copy(brief = long(it))) } + RemoteFeed.Sched("s", long(at + 9), "each hour", true, false, "p"),
            reviews = listOf(at - 6, at - 5).map { RemoteFeed.Change("chat-1", "$it", "wh", "on", long(it), "s", true, "p") } + RemoteFeed.Change("chat-1", "4", long(50), long(130), "w", long(at), false, "p"), swarm = swarm.takeIf { k and 2 != 0 },
        )
    }

    private fun feed(): ParityLane {
        val c = ParityAiCourse.Cases()
        fun fed(t: String) { val f = RemoteFeed.decode(t); c.ask("feed", { put("text", t) }, list(f?.let(RemoteFeed::encode), f?.let { small.encodeToString(RemoteFeed.serializer(), it.clipped(1)) }, RemoteNotices.going(f))) }
        for (t in feeds + ParityStir.documents("remote feeds", feeds)) fed(t)
        fed(small.encodeToString(RemoteFeed.serializer(), RemoteFeed(listOf(RemoteFeed.Crew("chat-1", "T", (1..32).map { RemoteFeed.Task("t$it", "scout", "done") })))))
        for (k in 0..3) fed(small.encodeToString(RemoteFeed.serializer(), feedOf(k)))
        // Too much to send whole, so fewer of each: and past any cutting, none.
        for ((n, long) in listOf(30 to 9_000, 30 to 200_000)) RemoteFeed(crews = List(n) { RemoteFeed.Crew("chat-$it", "T", listOf(RemoteFeed.Task("t1", "scout", "done"))).copy(limit = "l".repeat(long)) }).let { f -> c.ask("large", { put("crews", n); put("limit", long) }, JsonPrimitive(held(RemoteFeed.encode(f)))) }
        // As long as may be sent to the character, one past it, and too long however few of the rest are sent.
        fun wide(n: Int) = RemoteFeed(listOf(RemoteFeed.Crew("c", "T", emptyList())), profiles = listOf(RemoteFeed.Profile("n".repeat(n), 30)))
        fun wideSwarm(n: Int) = SwarmFeed(1, drafts = listOf(SwarmFeed.DraftStatus("c1", "u1", "t", "held")), orders = listOf("n".repeat(n)))
        val (most, mostSwarm) = RemoteFeed.BYTES_MOST - RemoteFeed.encode(wide(0)).length to SwarmFeed.BYTES_MOST - SwarmFeed.encode(wideSwarm(0)).length
        for (more in listOf(0, 1, 500)) { c.ask("wide", { put("name", most + more) }, JsonPrimitive(held(RemoteFeed.encode(wide(most + more))))); c.ask("wide-swarm", { put("name", mostSwarm + more) }, JsonPrimitive(held(SwarmFeed.encode(wideSwarm(mostSwarm + more))))) }
        fun shown(t: String) { val f = SwarmFeed.decode(t); c.ask("swarm", { put("text", t) }, list(f?.let(SwarmFeed::encode), f?.campaigns?.map(SwarmFeed::print), f?.classes?.map(SwarmFeed::print), f?.journal?.map(SwarmFeed::print), f?.journal?.let(SwarmFeed::batchPrint))) }
        val swarms = listOf("""{"classes":[{"cls":"a","words":"w","paused":true,"campaign":" "}]}""", SwarmFeed.encode(swarm), "{}", """{"campaigns":[{"id":"c1"}]}""", "", """{"classes":[{"cls":"a","words":"w","paused":false}],"journal":[{"campaign":"c","n":1,"title":"t","outcome":"o","by":"b"}]}""")
        for (t in swarms + ParityStir.documents("swarm feeds", swarms)) shown(t)
        val row = swarm.journal[0]
        for ((rows, drafts, long) in listOf(Triple(70, 10, 10), Triple(3, 210, 10), Triple(61, 250, 3_000), Triple(60, 1, 200_000), Triple(9, 30, 9_000))) {
            val f = SwarmFeed(1, List(11) { SwarmFeed.CampaignCard("c$it", "n", "d", "running") }, List(rows) { row.copy(n = (it * 7) % 71, why = "w".repeat(long)) }, List(drafts) { SwarmFeed.DraftStatus("c1", "u$it", "t", "held") })
            c.ask("swarm-large", { put("rows", rows); put("drafts", drafts); put("why", long); put("row", small.encodeToString(SwarmFeed.Row.serializer(), row)) }, JsonPrimitive(held(SwarmFeed.encode(f))))
        }
        // What is held for the person first, however old, and each campaign's in turn (B819).
        val told = listOf(3 to "held", 1 to "held", 2 to "held", 300 to "kept", 1 to "undone").flatMap { (k, o) -> (0 until 24).map { i -> SwarmFeed.Row("c$k", i * 3 + k, "t", o, "x", reversed = i % 7 == 5, standing = if (i % 5 == 4) 999 else if (i % 2 == 0) i * 3 + k else 0, why = "w".repeat(40)) } }
        for (why in listOf(0, 1_500, 5_000, 90_000)) { val t = small.encodeToString(SwarmFeed.serializer(), SwarmFeed(journal = told.map { it.copy(title = "t".repeat(why)) })); c.ask("swarm", { put("text", t) }, SwarmFeed.decode(t).let { f -> list(f?.let(SwarmFeed::encode), f?.campaigns?.map(SwarmFeed::print), f?.classes?.map(SwarmFeed::print), f?.journal?.map(SwarmFeed::print), f?.journal?.let(SwarmFeed::batchPrint)) }) }
        for (n in listOf(0, 1, 50, 51, 401)) c.ask("pages", { put("rows", n); put("row", small.encodeToString(SwarmFeed.Row.serializer(), row)) }, SwarmFeed.pages(List(n) { row.copy(n = it) }).let { ps -> list(ps.size, ps.map { p -> listOf(p.size, p.first().n, held(SwarmFeed.encodePage(p))) }) })
        val pages = listOf("""[{"campaign":"c1","n":3,"title":"Line: A","outcome":"kept","by":"x"}]""", "{}", "", """[{"n":1}]""")
        for (t in listOf<String?>(null) + pages + ParityStir.documents("swarm pages", pages.take(1))) c.ask("page", { put("text", opt(t)) }, JsonPrimitive(SwarmFeed.encodePage(SwarmFeed.decodePage(t))))
        for (id in listOf("c1", "a/b-c_d", "\u00e9\ud83d\ude00x", "n".repeat(61), "")) c.ask("page-path", { put("id", id) }, JsonPrimitive(SwarmFeed.pagePath(id, 2)))

        val ran = RemoteFeed.Crew("chat-1", "t".repeat(90), listOf(RemoteFeed.Task("t1", "scout", "done", report = "First."), RemoteFeed.Task("t2", "scout", "done", report = "r".repeat(210)), RemoteFeed.Task("t3", "scout", "done", report = " ")))
        val asks = RemoteFeed.Question("chat-1", "q1", "w".repeat(41), "t".repeat(161), "d")
        val states = listOf(RemoteFeed(listOf(ran.copy(over = true, tasks = emptyList(), limit = " "))), null, RemoteFeed(), RemoteFeed(listOf(ran)), RemoteFeed(listOf(ran.copy(over = true))), RemoteFeed(listOf(ran.copy(over = true, tasks = emptyList(), limit = "Its budget is spent.")), listOf(asks, asks.copy(id = "q2", who = " "))), RemoteFeed(listOf(ran.copy(over = true, tasks = emptyList()), ran.copy(conversation = "chat-2")), listOf(asks)))
        for (a in states) for (b in states.filterNotNull()) c.ask("notices", { put("before", opt(a?.let(RemoteFeed::encode))); put("after", RemoteFeed.encode(b!!)) }, list(RemoteNotices.between(a?.let(RemoteFeed::encode)?.let(RemoteFeed::decode), RemoteFeed.decode(RemoteFeed.encode(b!!))!!).map { listOf(it.key, it.title, it.line) }, RemoteNotices.going(a)))
        c.ask("values", {}, list(listOf(RemoteFeed.MOST, RemoteFeed.ITEM_MOST, RemoteFeed.BYTES_MOST), listOf(SwarmFeed.MOST_ROWS, SwarmFeed.MOST_DRAFTS, SwarmFeed.BYTES_MOST, SwarmFeed.REASON_CHARS, SwarmFeed.PAGE, SwarmFeed.PAGES)))
        return ParityLane("remote-feed", "com.kaiharimoto.mastertool.core.ai.remote.RemoteFeed, RemoteNotices, and core.ai.swarm.SwarmFeed", c.all)
    }

    // ---- remote-door -----------------------------------------------------------------------------------------------------

    private fun ParityAiCourse.Cases.throttle(limits: List<Int>, steps: List<Pair<String, Long>>) {
        val d = if (limits.isEmpty()) DoorThrottle() else DoorThrottle(limits[0], limits[1], limits[2], limits[3])
        ask("throttle", { put("limits", element(limits)); put("steps", element(steps)) }, element(steps.map { (who, now) -> if (now < 0) { d.release(who); "" } else d.admit(who, now) }))
    }

    private fun ParityAiCourse.Cases.slots(most: Int, each: Int, steps: List<List<String>>) {
        val s = Slots<String>(most, each)
        ask("slots", { put("most", most); put("each", each); put("steps", element(steps)) }, element(steps.map { x ->
            when (x[0]) { "in" -> when (val a = s.admit(x[1], x[2])) { is Slots.Admit.In -> listOf("in", a.evicted, s.size); Slots.Admit.Refused -> listOf("no", null, s.size) }; "proved" -> { s.proved(x[1]); listOf(s.isProved(x[1]), s.size) }; else -> { s.ended(x[1]); listOf(s.isProved(x[1]), s.size) } }
        }))
    }

    private fun ParityAiCourse.Cases.window(steps: List<List<Any>>) {
        val w = RemotePairing.open(1_000, bytes(3))
        ask("window", { put("steps", element(steps)) }, element(steps.map { x ->
            val now = x[1] as Long
            when (x[0]) {
                "try" -> RemotePairing.attempt(w, now, x[2] as String, RemotePairing.proof(if (x[3] as Boolean) w.secret else bytes(4)(16), x[2] as String), setOf("b".repeat(64))).let { o -> when (o) { is RemotePairing.Outcome.Paired -> listOf("paired", o.fingerprint); is RemotePairing.Outcome.Refused -> listOf(o.why, o.closed) } }
                "short" -> RemotePairing.attempt(w, now, "a".repeat(64), byteArrayOf(1, 2)).let { listOf((it as RemotePairing.Outcome.Refused).why, it.closed) }
                "fail" -> { RemotePairing.fail(w); listOf(w.failures, w.closed) }
                else -> listOf(w.open(now), w.secondsLeft(now), w.failures, w.used, w.closed)
            }
        }))
    }

    private fun door(): ParityLane {
        val c = ParityAiCourse.Cases()
        val r = SplitMix(72)
        c.throttle(emptyList(), List(5) { "a" to 0L } + ("a" to -1L) + ("a" to 1L) + List(9) { "b$it" to 2L } + ("b0" to 60_002L))
        // The door's own limits: ten a minute from one address, thirty in all.
        c.throttle(emptyList(), List(11) { listOf("a" to 0L, "a" to -1L) }.flatten()); c.throttle(emptyList(), List(32) { listOf("x$it" to 0L, "x$it" to -1L) }.flatten())
        c.throttle(listOf(2, 5, 99, 99), listOf("a" to 0L, "a" to 1L, "a" to 2L, "b" to 3L, "b" to 4L, "c" to 5L, "d" to 6L, "a" to 60_000L, "a" to 60_001L, "a" to 60_002L))
        c.throttle(listOf(9, 9, 2, 1), listOf("a" to -1L, "a" to 0L, "a" to 1L, "b" to 1L, "c" to 1L, "a" to -1L, "z" to -1L, "c" to 2L, "d" to 3L))
        fun throttled(s: SplitMix) { var now = 0L; c.throttle(if (s.below(2) == 0) emptyList() else List(4) { s.between(1, 6) }, List(s.between(5, 40)) { now += s.below(9_000); s.pick(listOf("a", "a", "b", "c")) to if (s.below(3) == 0) -1L else now }) }
        c.slots(2, Int.MAX_VALUE, listOf(listOf("in", "1", "a"), listOf("in", "2", "a"), listOf("in", "3", "a"), listOf("proved", "2"), listOf("proved", "1"), listOf("proved", "3"), listOf("in", "4", "a"), listOf("ended", "2"), listOf("in", "4", "a"), listOf("in", "5", "b"), listOf("ended", "9")))
        c.slots(4, 1, listOf(listOf("in", "1", "a"), listOf("in", "2", "a"), listOf("in", "3", "b"), listOf("proved", "1"), listOf("in", "4", "a"), listOf("in", "4", "a"), listOf("in", "5", "c"), listOf("in", "6", "d"))); c.slots(0, 3, listOf(listOf("in", "1", "a")))
        fun slotted(s: SplitMix) = c.slots(s.between(1, 4), s.pick(listOf(1, 2, 9)), List(s.between(5, 30)) { when (s.below(5)) { 0, 1, 2 -> listOf("in", "${s.below(9)}", s.pick(listOf("a", "b", ""))); 3 -> listOf("proved", "${s.below(9)}"); else -> listOf("ended", "${s.below(9)}") } })
        repeat(25) { throttled(r); slotted(r) }
        ParityStir.made("remote door") { i, s -> if (i % 2 == 0) throttled(s) else slotted(s); listOf(Unit) }
        for (a in listOf("https://made.up", " http://made.up/ ", "made.up:443", "https://http://made.up", "", " ", "https://", "made.up/x", "ada_@made.up", "a b", "HTTPS://made.up", "made.up//")) c.ask("url", { put("address", a) }, opt(DoorThrottle.url(a)))

        val print = "a1".repeat(32)
        val end = 1_000L + RemotePairing.WINDOW_MS
        c.window(listOf(listOf("look", 1_000L), listOf("look", end - 1), listOf("look", end - 999), listOf("look", end - 1_000), listOf("look", end), listOf("try", end, print, true), listOf("try", 2_000L, print.uppercase(), true), listOf("look", 2_000L), listOf("try", 2_000L, print, true)))
        c.window(listOf(listOf("try", 2_000L, "short", true), listOf("try", 2_000L, "g".repeat(64), true), listOf("try", 2_000L, "a".repeat(63) + "g", false), listOf("try", 2_000L, "B".repeat(64), true), listOf("short", 2_000L), listOf("look", 2_000L), listOf("try", 2_000L, print, false), listOf("look", 2_000L), listOf("try", 2_000L, print, true)))
        c.window(List(4) { listOf("fail", 2_000L) } + listOf(listOf("look", 2_000L), listOf("fail", 2_000L), listOf("look", 2_000L), listOf("try", 2_000L, print, true)))
        c.ask("no-window", {}, (RemotePairing.attempt(null, 5, print, byteArrayOf()) as RemotePairing.Outcome.Refused).let { list(it.why, it.closed) })
        val code = RemotePairing.qr("192.168.0.9", 4711, bytes(3)(16), print.uppercase())
        val secret = ParityJson.hex(bytes(3)(16))
        val codes = listOf(code, " $code\n", "NMTR1::1:$secret:$print", "NMTR1:a:65535:${secret.uppercase()}:${print.uppercase()}", "NMTR1:a:65536:$secret:$print", "NMTR1:a:0:$secret:$print", "NMTR1:a:x:$secret:$print", "NMTR1:a:1:${secret.drop(2)}:$print", "NMTR1:a:1:${secret.drop(1)}:$print", "NMTR1:a:1:${"z".repeat(32)}:$print", "NMTR1:a:1:g${secret.drop(1)}:$print", "NMTR1:a:1:${secret.dropLast(1)}g:$print", "NMTR1:a:1:$secret:${print.drop(1)}", "NMTR1:a:1:$secret:$print:x", "NMTR1:a:1:$secret", "nmtr1:a:1:$secret:$print", "", "NMTR1:NMTR1:a:1")
        for (t in codes + ParityStir.texts("remote codes", codes, listOf("NMTR1:", ":", "1", "a1", "0"))) c.ask("code", { put("text", t) }, element(RemotePairing.read(t)?.let { listOf(it.address, it.port, ParityJson.hex(it.secret), it.deskFingerprint) }))
        c.ask("qr", {}, list(code, ParityJson.hex(RemotePairing.proof(bytes(3)(16), print.uppercase()))))
        val requests = listOf(RemotePairing.encode(RemotePairing.Request("Ada's phone", "cHJvb2Y=", "a2V5")), """{"name":"","proof":"p","approvalKey":"k","x":1}""", """{"name":"n","proof":" ","approvalKey":"k"}""", """{"name":"n","proof":"p","approvalKey":""}""", """{"name":"n","proof":"p","approvalKey":" "}""", """{"name":"${"n".repeat(1_959)}","proof":"p","approvalKey":"k"}""", """{"name":"${"n".repeat(1_960)}","proof":"p","approvalKey":"k"}""", """{"proof":"p","approvalKey":"k"}""", """{"name":"${"n".repeat(2_000)}","proof":"p","approvalKey":"k"}""", "", "{}")
        for (t in requests + ParityStir.documents("remote requests", requests)) c.ask("request", { put("text", t) }, opt(RemotePairing.request(t)?.let(RemotePairing::encode)))
        for (n in listOf(15, 16, 17)) c.ask("open", { put("bytes", n) }, runCatching { RemotePairing.open(5) { bytes(3)(n) } }.fold({ list(ParityJson.hex(it.secret), it.openedAt, it.until) }, { list("no", it.message) }))

        for (api in listOf(26, 27, 28, 29, 30, 35)) for (lock in listOf(null, true, false)) for (bio in listOf(null, true, false)) c.ask("plan", { put("api", api); put("lock", element(lock)); put("bio", element(bio)) }, ApprovalKeyPlan.read(api, { lock ?: error("cannot say") }, { bio ?: error("cannot say") }).let { list(it.plan.name, it.why, ApprovalKeyPlan.of(api, lock ?: false, bio ?: false).name) })
        c.ask("values", {}, list(listOf(ApprovalKeyPlan.NO_LOCK, ApprovalKeyPlan.INVALIDATED, ApprovalKeyPlan.UNREADABLE), ApprovalKeyPlan.VALIDITY_SECONDS, DoorThrottle.MINUTE, DoorThrottle.PATH, RemotePairing.WINDOW_MS, listOf(RemotePairing.SECRET_BYTES, RemotePairing.MOST), RemotePairing.MOST_FAILURES))
        return ParityLane("remote-door", "com.kaiharimoto.mastertool.core.ai.remote.DoorThrottle, Slots, RemotePairing, PairingWindow, ApprovalKeyPlan", c.all)
    }

    // ---- lounge-auth -----------------------------------------------------------------------------------------------------

    private fun ParityAiCourse.Cases.locked(limits: List<Long>, steps: List<Triple<String, String, Long>>) {
        val l = if (limits.isEmpty()) Lockouts() else Lockouts(limits[0].toInt(), limits[1], limits[2], limits[3].toInt())
        ask("lockouts", { put("limits", element(limits)); put("steps", element(steps.map { listOf(it.first, it.second, it.third) })) }, element(steps.map { (op, who, now) -> when (op) { "wrong" -> l.failed(who, now).let { listOf(it.failures, it.until, l.size, it.waiting(it.until), it.waiting(it.until - 1)) }; "right" -> { l.passed(who); listOf(l.size) }; else -> listOf(l.waitMs(who, now)) } }))
    }

    private fun lounge(): ParityLane {
        val c = ParityAiCourse.Cases()
        val salts = listOf("", "00ff10", "73616c74")
        for (p in listOf("", "made-up-code", "\u00e9t\u00e9 \ud83d\ude00", "k".repeat(64), "k".repeat(65))) for (s in salts) for (n in listOf(1, 2, 60)) c.ask("hash", { put("code", p); put("salt", s); put("n", n) }, JsonPrimitive(LoungeAuth.hash(p, ParityJson.unhex(s), n)))
        val stored = LoungeAuth.hash("made-up-code", ParityJson.unhex("73616c74"), 3)
        val parts = stored.split('$')
        fun kept(i: Int, x: String) = parts.toMutableList().also { it[i] = x }.joinToString("$")
        val texts = listOf(
            stored, kept(3, parts[3].uppercase()), kept(3, parts[3].dropLast(2)), kept(3, parts[3].dropLast(1)), kept(3, ""), kept(2, ""), kept(2, "xx"), kept(2, "7361+c74"), kept(1, "0"), kept(1, "-3"), kept(1, "+3"), kept(1, "10000001"), kept(1, "x"), kept(0, "sha256"), "$stored$", parts.take(3).joinToString("$"), "", kept(2, "+1-1"), kept(2, "\uff17\uff13616c74"), kept(2, "\uff26\uff26"), kept(3, "00".repeat(32)),
        )
        for (t in texts) for (p in listOf("made-up-code", "Made-up-code", "")) c.ask("verify", { put("code", p); put("stored", t) }, JsonPrimitive(LoungeAuth.verify(p, t)))
        // Salts and hashes that could be read an odd way, with the hash that reading would come to: none is one the app writes.
        fun odd(salt: String, bytes: ByteArray, hash: (String) -> String = { it }) = "pbkdf2-sha256$1$$salt$" + hash(ParityJson.hex(LoungeAuth.pbkdf2("a".encodeToByteArray(), bytes, 1, 32)))
        val wide = { h: String -> h.map { if (it in '0'..'9') it + ('\uff10' - '0') else it }.joinToString("") }
        for (t in listOf(odd("0g", byteArrayOf(16)), odd("01", byteArrayOf(1)), odd("01", byteArrayOf(1), wide), odd("01", byteArrayOf(1)) { it.take(40) }, odd("01", byteArrayOf(1)) { it + it }) + listOf("+1-1", "\uff26\uff26", "\uff41\uff46", "\u0661\u0662").map { odd(it, oddBytes(it)) }) c.ask("verify", { put("code", "a"); put("stored", t) }, JsonPrimitive(LoungeAuth.verify("a", t)))
        for ((k, m) in listOf("" to "", "0b".repeat(20) to "4869205468657265", "aa".repeat(131) to "00", "aa".repeat(64) to "ff".repeat(100))) c.ask("hmac", { put("key", k); put("message", m) }, JsonPrimitive(ParityJson.hex(LoungeAuth.hmacSha256(ParityJson.unhex(k), ParityJson.unhex(m)))))
        for (n in listOf(0, 1, 32, 33, 70)) c.ask("pbkdf2", { put("length", n) }, JsonPrimitive(ParityJson.hex(LoungeAuth.pbkdf2("password".encodeToByteArray(), "salt".encodeToByteArray(), 2, n))))

        c.locked(emptyList(), (1..20).map { Triple("wrong", "a", 0L) } + Triple("look", "a", 5L) + Triple("look", "b", 5L) + Triple("right", "a", 5L) + Triple("wrong", "a", 5L))
        c.locked(listOf(0, 10, 45, 2), listOf(Triple("wrong", "a", 0L), Triple("wrong", "a", 1L), Triple("wrong", "a", 2L), Triple("wrong", "a", 3L), Triple("wrong", "b", 4L), Triple("wrong", "c", 5L), Triple("look", "a", 6L), Triple("look", "b", 6L), Triple("look", "c", 6L), Triple("wrong", "d", 200L), Triple("look", "a", 200L)))
        c.locked(listOf(0, 1, 1_000_000, 9), (1..16).map { Triple("wrong", "a", 0L) })
        // Waits that end at one moment: the one the hash table holds first goes, in a table of sixteen, one that has grown, and one
        // where two share a bucket.
        for (who in listOf(listOf("c", "b", "a"), listOf("q", "a", "b"), listOf("a", "q", "b"), (1..14).map { "x${it * 7}" }, (1..30).map { "x${31 - it}" })) for (kept in listOf(2, 12, 25)) if (kept < who.size)
            c.locked(listOf(0L, 50L, 50L, kept.toLong()), who.map { Triple("wrong", it, 0L) } + who.map { Triple("look", it, 0L) } + Triple("wrong", who[0], 0L) + who.map { Triple("look", it, 0L) })
        fun tried(s: SplitMix) { var now = 0L; c.locked(listOf(s.below(3).toLong(), s.between(1, 40).toLong(), s.between(20, 300).toLong(), s.between(2, 5).toLong()), List(s.between(5, 40)) { now += 1 + s.below(30); Triple(s.pick(listOf("wrong", "wrong", "wrong", "right", "look")), s.pick(listOf("a", "b", "c", "d", "e", "f", "g")), now) }) }
        val r = SplitMix(73)
        repeat(40) { tried(r) }
        ParityStir.made("lounge lockouts") { _, s -> tried(s); listOf(Unit) }
        c.ask("values", {}, list(LoungeAuth.MIN_LENGTH, LoungeAuth.ITERATIONS, listOf(Lockout.FREE.toLong(), Lockout.FIRST_WAIT_MS, Lockout.MAX_WAIT_MS, Lockouts.CAP.toLong())))
        return ParityLane("lounge-auth", "com.kaiharimoto.mastertool.core.duel.lounge.LoungeAuth, Lockout, Lockouts", c.all)
    }

    /** What Kotlin's two hex digits read of a sign and of other scripts' digits. */
    private fun oddBytes(s: String): ByteArray = ByteArray(s.length / 2) { i -> s.substring(i * 2, i * 2 + 2).toInt(16).toByte() }

    fun lanes(): List<ParityLane> = listOf(messages(), mail(), feed(), door(), lounge())
}
