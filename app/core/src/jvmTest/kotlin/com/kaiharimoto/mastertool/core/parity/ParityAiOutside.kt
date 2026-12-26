package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.LatestWrites
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.advisor.Advisor
import com.kaiharimoto.mastertool.core.ai.providers.Providers
import com.kaiharimoto.mastertool.core.ai.trace.RunTrace
import com.kaiharimoto.mastertool.core.ai.trace.TraceBook
import com.kaiharimoto.mastertool.core.ai.usage.PlanUsage
import com.kaiharimoto.mastertool.core.ai.usage.Spend
import com.kaiharimoto.mastertool.core.ai.video.GeminiVideo
import com.kaiharimoto.mastertool.core.ai.video.YouTube
import com.kaiharimoto.mastertool.core.ai.vision.PictureFit
import com.kaiharimoto.mastertool.core.ai.vision.ReadCards
import com.kaiharimoto.mastertool.core.ai.vision.Vision
import com.kaiharimoto.mastertool.core.ai.web.ReplyCache
import com.kaiharimoto.mastertool.core.ai.web.UrlGuard
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.case
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.steps
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.words
import com.kaiharimoto.mastertool.core.search.CardIndex
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Runnable
import kotlinx.serialization.json.JsonPrimitive

/*
 * R6.7a's first lanes, what Ai reaches past the app and what it costs. `web-guard`: which addresses may be read (`UrlGuard`)
 * and which replies are kept (`ReplyCache`). `ai-spend`: runs counted off their traces. `ai-pictures`: a picture's size, its
 * type, whether a model sees one, and card names read off it. `ai-video`: a video's address, and one watched by Gemini.
 * `ai-advisor`: which model may advise which (Kotlin's own table, its model ids the only real ones here, with `Vision`'s
 * and `Prices`'). `ai-writes`: saves in their order. Every address, card and run is made up. A number stands in words.
 */
internal object ParityAiOutside {
    fun lanes(): List<ParityLane> = ParityTables.light(listOf(
        ParityLane("web-guard", "com.kaiharimoto.mastertool.core.ai.web: UrlGuard, ReplyCache", guard()),
        ParityLane("ai-spend", "com.kaiharimoto.mastertool.core.ai.usage: Spend, PlanUsage", spend()),
        ParityLane("ai-pictures", "com.kaiharimoto.mastertool.core.ai.vision: PictureFit, Vision, ReadCards", pictures()),
        ParityLane("ai-video", "com.kaiharimoto.mastertool.core.ai.video: YouTube, GeminiVideo", video()),
        ParityLane("ai-advisor", "com.kaiharimoto.mastertool.core.ai.advisor.Advisor", advisor()),
        ParityLane("ai-writes", "com.kaiharimoto.mastertool.core.ai.LatestWrites", writes()),
    ))

    private fun p(x: Any?) = JsonPrimitive("$x")
    /** Each word a list looks for, whole and with its last letter another. */
    private fun shortened(words: List<String>) = words.flatMap { listOf(it, it.dropLast(1) + "~") }
    private fun opt(s: Any?): String? = "$s".takeIf { it != "-" }

    // ---- Addresses ---------------------------------------------------------------------------------------------------

    private val hosts = listOf(
        "example.org", "EXAMPLE.org", "www.example.org:8443", "example.org:", "example.org:80x", "example.org.", "example.org..", ".", "..", "", ":443", "localhost", "LOCALHOST:8080", "localhost.", "app.localhost", "printer.local", "nas.lan", "db.internal", "router.home.arpa", "home.arpa", "box.localdomain", "local", "mylocal", "local.example",
        "xn--n3h.example", "8.8.8.8", "1.1.1.1:443", "0.0.0.0", "0.1.2.3", "9.255.255.255", "10.0.0.1", "10.255.255.255", "11.0.0.0", "100.63.255.255", "100.64.0.1", "100.127.255.255", "100.128.0.1", "126.255.255.255", "127.0.0.1", "127.1.2.3", "128.0.0.1", "169.253.0.1", "169.254.169.254", "169.255.0.1", "172.15.255.255", "172.16.0.1", "172.31.255.255", "172.32.0.1",
        "191.255.255.255", "192.0.0.8", "192.0.1.0", "192.167.255.255", "192.168.0.1", "192.169.0.1", "198.17.255.255", "198.18.0.1", "198.19.255.255", "198.20.0.1", "223.255.255.255", "224.0.0.1", "239.255.255.250", "240.0.0.1", "255.255.255.255", "127.0.0.1.",
        "2130706433", "0x7f000001", "0x7f.1", "0177.0.0.1", "127.1", "127.0.1", "012.0.0.01", "0xc0.0xa8.0.1", "0X7F.0.0.1", "3232235777", "0xA9FEA9FE", "017700000001", "256.0.0.1", "1.2.3.4.5", "08.0.0.1", "4294967295", "4294967296", "1.2.3.256", "1.2.65535", "1.2.65536", "1.16777215", "1.16777216", "example.123", "example.0x1f", "example.0x", "0x", "0x.0x.0x.0x", "0", "00", "000000000000", "0000000000000", "0000000000010.1",
        "99999999999999", "134744072", "+8.8.8.8", "-1.8.8.8", "8.-1.8.8", "8.8.8.+8", "0+7.0.0.1", "0-1.1.1.1", "0x+a.0.0.1", "+.1", "1..2", ".1.2.3", "1.2.3.", "127.0.0.%31", "exa%6dple.org", "\uff11\uff12\uff17.0.0.1", "\u00e9xample.org", "exa\u017fple.org", "exa mple.org", "exam\tple.org", "exam\u0007ple.org", "exam\u007fple.org", "exam\u0085ple.org", "exam\u00a0ple.org",
        "[::1]", "[0:0:0:0:0:0:0:1]", "[::]", "[::2]", "[1::]", "[fbff::1]", "[fc00::1]", "[fd12:3456::1]", "[fe00::1]", "[fe7f::1]", "[fe80::1]", "[FE80::abcd]", "[febf::1]", "[fec0::1]", "[feff::1]", "[ff02::1]", "[2606:4700:4700::1111]", "[::ffff:8.8.8.8]", "[::ffff:127.0.0.1]", "[::ffff:7f00:1]", "[::FFFF:10.0.0.1]", "[::ffff:169.254.169.254]", "[::127.0.0.1]", "[::8.8.8.8]", "[::fffe:127.0.0.1]",
        "[64:ff9b::192.168.0.1]", "[64:ff9b::8.8.8.8]", "[64:ff9b:0:0:0:1:c0a8:1]", "[64:ff9c::192.168.0.1]", "[65:ff9b::192.168.0.1]", "[2002:c0a8:0001::]", "[2002:808:808::]", "[2003:c0a8:0001::]", "[::1]:8443", "[::1]:", "[2606::1]:44x", "[2606::1]:", "[2606::1]x", "[2606::1]:443", "[fe80::1%25eth0]", "[::1", "[]", "[:]", "[::]]", "[not:an:address]", "[1:2:3:4:5:6:7:8:9]", "[1:2:3:4:5:6:7:8]", "[1:2:3:4:5:6:7]", "[1:2:3:4:5:6:7::]", "[1:2:3:4:5:6:7:8::]", "[::1:2:3:4:5:6:7:8]", "[::1:2:3:4:5:6:7]",
        "192.0.0.200", "203.0.113.200", "192.88.99.200", "192.168.200.1", "xn--1-", "127.0.0.xn--1-", "xn--2130706433-", "xn--localhost-", "XN--Local-.example", "a.xn--x-.example", "xn--", "xn--.example", "xn--a-b.example", "xn--n3h", "x-.example",
        "0127.0.0.1", "010.8.8.8", "8.8.8.08", "8.8.8.8.", "8.8.8.8..", "0x8.8.8.8", "8.8.2056", "[::ffff:8.8.8.08]", "[::ffff:0127.0.0.1]", "[::ffff:8.8.8.0]", "8.8.8.0",
        "192.0.2.1", "192.0.3.1", "192.88.98.1", "192.88.99.1", "198.51.100.1", "198.51.100.200", "198.51.101.1", "203.0.113.1", "203.0.114.1",
        "[64:ff9b:1::8.8.8.8]", "[64:ff9b:1::a00:1]", "[64:ff9b:0:1::8.8.8.8]", "[100::1]", "[1fff::1]", "[2000::1]", "[3ffe::1]", "[3fff::1]", "[3fff:fff::1]", "[3fff:1000::1]", "[4000::1]", "[5f00::1]", "[8000::1]", "[::ffff:0:8.8.8.8]",
        "[2001::1]", "[2001:0:808:808::1]", "[2001:20::1]", "[2001:1ff::1]", "[2001:200::1]", "[2001:db7::1]", "[2001:db8::1]", "[2001:db9::1]", "[2606:4700::5efe:10.0.0.1]", "[2606:4700::200:5efe:10.0.0.1]", "[2606:4700::200:5efe:8.8.8.8]", "[2606:4700::100:5efe:10.0.0.1]", "[2606:4700::5eff:10.0.0.1]", "[2002:808:808::5efe:10.0.0.1]",
        "[1::2::3]", "[:::]", "[1:::2]", "[12345::]", "[0001::]", "[00001::1]", "[2606::00001]", "[::ffff:1.2.3]", "[::ffff:1.2.3.256]", "[::ffff:1.2.3.0001]", "[::ffff:1.2.3.]", "[::1.2.3.4:5]", "[1.2.3.4::]", "[127.0.0.1::1]", "[1:2:3:4:5:6:1.2.3.4]", "[1:2:3:4:5:6:7:1.2.3.4]", "[::g]", "[\u017f::1]", "[::\uff11]", "[::ffff:\uff11.2.3.4]", "[ ::1]", "[::1]]:80", "x[::1]", "[::ffff:+1.2.3.4]",
        // Each a wall's edge: one part, one digit, one bit or one group more than is read.
        "1.2.3.4.0", "8.8.8.8.0", "00000000000010.0.0.1", "0000000000010.0.0.1", "[fd01::1]", "[fc01::1]", "[fe81::1]", "[ff01::1]", "[::1:0:7f00:1]", "[0:0:0:1::7f00:1]", "[64:ff9b:1::7f00:1]", "[64:ff9b::1:7f00:1]", "[::8.8.0.1]", "[::8.8.0.0]", "[::ffff:192.0.0.8]", "[::ffff:192.0.1.0]", "[2002:c000:8:900::]", "[2002:c000:900:8::]", "[2002:7f00:808::]", "[2606::255.1.1.1]", "[2606::256.1.1.1]", "[::ffff:255.1.1.1]", "[2606::+1]", "[2606:+1::]", "[2606::-1]", "[1:2:3::4:]",
    )

    private val addresses = hosts.map { "https://$it/" } + listOf(
        "https://example.org/a?x=1#top", "  https://www.example.org  ", "HTTPS://Example.ORG/P", "\u2003https://example.org\n", "http\u017f://example.org/", "http\u017f://127.0.0.1/", "http://example.org", "ftp://example.org", "file:///etc/x", "example.org", "", " ", "javascript:alert(1)", "https:/example.org", "https:example.org", "https//example.org", "https://", "https:///", "https://?", "https://#",
        "https://example.org/to?next=http://127.0.0.1", "https://example.org#@127.0.0.1", "https://example.org?@127.0.0.1", "https://some@127.0.0.1/", "https://a:b@example/", "https://example@127.0.0.1/", "https://example.org\\@127.0.0.1/", "https://127.0.0.1\\.example.org/", "https:///127.0.0.1/", "https://127.0.0.1", "https://127.0.0.1?x", "https://127.0.0.1#x", "https://[::1]", "https://[::1]?x", "https://[::1#x]", "https://[::1/x]", "xhttps://example.org", "https://https://example.org",
    )

    private val pieces = listOf("https://", "http://", "[", "]", "::", ":", ".", "..", "@", "\\", "%", "/", "?", "#", "0x", "0", "127", "10", "192.168", "ffff", "::ffff:", "64:ff9b::", "2002:", "fe80", "localhost", ".local", ".lan", "1", "255", "256", "+", "-", " ", "\uff11", "\u017f", "7f", "example", "2130706433")

    /** A host of numbers written every way a resolver takes one, and a few it does not. */
    private fun numbered(r: SplitMix): String {
        fun one(most: Long): String {
            val n = r.below(1_000_003).toLong() * 4_295 % (most + 1)
            return when (r.below(6)) { 0 -> "0x" + n.toString(16); 1 -> "0" + n.toString(8); 2 -> "00$n"; 3 -> (n + most).toString(); else -> "$n" }
        }
        if (r.below(3) == 0) {
            fun group() = listOf("0", "0", "ffff", "7f00", "a00", "c0a8", "64", "ff9b", "2002", "fe80", "808", "1").let { it[r.below(it.size)] }
            val left = List(r.below(5)) { group() }.joinToString(":")
            val right = List(r.below(4)) { group() }.joinToString(":")
            return "[$left${if (r.below(5) == 0) ":" else "::"}$right${if (r.below(3) == 0) (if (right.isEmpty()) "" else ":") + "${r.below(260)}.${r.below(256)}.0.1" else ""}]"
        }
        val parts = 1 + r.below(4)
        val lead = listOf(127L, 10L, 172L, 192L, 169L, 100L, 198L, 224L, 8L, 0L)[r.below(10)]
        return List(parts) { i -> if (i == 0 && parts > 1 && r.below(3) > 0) "$lead" else one(if (i == parts - 1) (1L shl (8 * (5 - parts))) - 1 else 255) }.joinToString(".")
    }

    private fun guard(): List<ParityCase> = buildList {
        val r = SplitMix(67_001)
        val made = List(400) { "https://${numbered(r)}${listOf("", "/", ":443/", "./", "?q")[r.below(5)]}" }
        val shaken = ParityStir.texts("an address", addresses, pieces) + ParityStir.drawn("a host in numbers") { "https://${numbered(it)}/" }
        for ((name, all) in listOf("addresses" to addresses, "hosts in numbers" to made, "shaken addresses" to shaken))
            for ((i, some) in all.chunked(60).withIndex()) add(case("$name, ${i + 1}", "refusal", "of" to words(some), expect = words(some.map { UrlGuard.refusal(it) })))
        val bare = hosts.map { it.trim('[', ']').lowercase() } + List(200) { numbered(r).trim('[', ']') }
        for ((i, some) in (bare + ParityStir.texts("a bare host", bare, pieces)).filter { h -> h.all { it.code < 0x7F } }.chunked(100).withIndex())
            add(case("read as numbers, ${i + 1}", "numbers", "of" to words(some), expect = words(some.map { "${UrlGuard.ipv4(it)} ${UrlGuard.ipv6(it)}" })))
        // What a name was looked up to, first byte first.
        val told = bare.mapNotNull { h -> UrlGuard.ipv6(h)?.joinToString("") { it.toString(16).padStart(4, '0') } ?: UrlGuard.ipv4(h)?.takeIf { it in 0..0xFFFFFFFFL }?.toString(16)?.padStart(8, '0') } +
            listOf("", "08", "080808", "0808080808", "0".repeat(30), "0".repeat(34))
        for ((i, some) in told.distinct().chunked(100).withIndex())
            add(case("looked up, ${i + 1}", "looked-up", "of" to words(some), expect = words(some.map { h -> UrlGuard.addressRefused(h.chunked(2).map { it.toInt(16).toByte() }.toByteArray()) })))
        // Where a page's answer sends its reader.
        val from = listOf("https://page.example/a/b/c?q=1#part", "https://page.example", "https://page.example/", "https://page.example?q=/x", "https://page.example:8443/a//b/", " https://[2606::1]/a/../b ")
        val sent = listOf("https://other.example/x", "HTTP://other.example", "//other.example/x?y=2", "//other.example", "/x", "/x?y=2#z", "/x/../../y/.", "x", "x/y?to=../z", "./x", "../x", "../../../x", ".", "..", "", "  ", "?y=2", "?", "#z", "a:b", "1a:b", "/a:b", "x/a:b", "mailto:x", "\\\\other.example", "...", "a//b", "//", "/", "x#../y", " /x ")
        val asked = from.flatMap { a -> sent.map { a to it } }
        add(case("where an answer sends its reader", "redirect", "at" to words(asked.map { it.first }), "to" to words(asked.map { it.second }), expect = words(asked.map { (a, l) -> UrlGuard.resolved(a, l) })))
        val bodies = listOf("{}", """{"error":{"code":"x"}}""", """{"error":null}""", """{"parse":{"title":"x"}}""", "[]", "\"error\"", "<html>", "", "  ", "null", """{"cardData":{}}""", """{"a":{"error":1}}""")
        val ages = listOf(0L, -5L, -3_600_000L, -3_600_001L, -ReplyCache.WEEK, ReplyCache.WEEK - 1, ReplyCache.WEEK, Long.MAX_VALUE)
        val readers = listOf<Pair<String, ((String) -> Boolean)?>>("none" to null, "titled" to { it.contains("title") }, "never" to { false })
        add(case("replies kept and served", "cache", "bodies" to words(bodies), "ages" to words(ages), expect = words(bodies.flatMap { b -> readers.map { (_, f) -> "${ReplyCache.keep(b, f)} ${ages.map { ReplyCache.serve(b, it, f) }}" } } + ReplyCache.WEEK)))
    }

    // ---- What the runs used ------------------------------------------------------------------------------------------

    private fun window(w: Spend.Window) = "${w.runs} ${w.rounds} ${w.usage} ${w.dollars} ${w.unpriced}"

    private const val NOW = 1_800_000_000_000L

    private fun runs(r: SplitMix, n: Int): String = List(n) { i ->
        val ago = listOf(0L, 1L, Spend.HOUR, 5 * Spend.HOUR - 1, 5 * Spend.HOUR, Spend.DAY - 1, Spend.DAY, 3 * Spend.DAY, Spend.WEEK - 1, Spend.WEEK, 30 * Spend.DAY, -1L)[r.below(12)]
        val used = r.below(5) > 0
        TraceBook.line(RunTrace(
            id = "r$i", provider = listOf("anthropic", "openai", "claude-code", "codex")[r.below(4)], model = listOf("m1", "m2")[r.below(2)], started = NOW - ago,
            rounds = List(r.below(4)) { RunTrace.Round(input = 10, output = 1) }, usage = if (used) Usage(r.below(9000).toLong(), r.below(900).toLong(), r.below(400).toLong(), r.below(300).toLong()) else Usage(),
            costUsd = if (r.below(3) == 0) null else r.below(5000) / 1000.0,
        ))
    }.joinToString("\n")

    private fun spend(): List<ParityCase> = buildList {
        val r = SplitMix(67_101)
        val providers = Providers.all.map { it.id } + listOf("", "nobody", "Anthropic")
        add(case("whose runs go through a plan", "plans", "of" to words(providers), expect = words(providers.map { Spend.isPlan(it) })))
        fun counted(name: String, text: String, now: Long) {
            val traces = TraceBook.read(text)
            val said = listOf("anthropic", "openai", "claude-code").flatMap { who ->
                listOf(null, "m1").flatMap { m -> Spend.api(traces, now, who, m).let { a -> listOf("${a.provider} ${a.model}", window(a.day), window(a.week), Spend.words(a.day, "today"), Spend.words(a.week, "this week")) } } +
                    Spend.plan(traces, now, who).let { listOf(it.provider, window(it.fiveHours), window(it.week), Spend.planWords(it)) }
            }
            add(case(name, "count", "traces" to p(text), "now" to p(now), expect = words(said + window(Spend.window(traces, now, 10)))))
        }
        counted("no runs", "", NOW)
        val seeds = List(24) { runs(r, 1 + it) }
        seeds.forEachIndexed { i, t -> counted("runs $i", t, NOW + listOf(0, 0, 500)[i % 3]) }
        counted("numbers past the end", """{"provider":"anthropic","started":-9223372036854775808,"usage":{"input":9223372036854775807,"output":9}}""" + "\n" + """{"provider":"anthropic","started":-9223372036854775808,"usage":{"input":9223372036854775807,"cacheRead":4},"costUsd":0.0}""", Long.MIN_VALUE)
        ParityStir.documents("a run's trace", seeds.flatMap { it.split("\n") }.filter { it.isNotEmpty() }).chunked(8).forEachIndexed { i, some -> counted("shaken runs $i", some.joinToString("\n"), NOW) }
        val none = PlanUsage.read("{\"five_hour\":1}", 7)
        add(case("a plan's own reading", "plan", expect = words(listOf(none.source, none.windows, none.at, none.week, PlanUsage.read(null, 7) == PlanUsage.none(7), PlanUsage.NONE_WORDS, PlanUsage.FIVE_HOUR, PlanUsage.SEVEN_DAY, PlanUsage.Reading("a", listOf(PlanUsage.Window("five_hour", 1.0), PlanUsage.Window("seven_day", 62.5, 9))).week?.usedPercent, Spend.HOUR, Spend.DAY, Spend.WEEK))))
    }

    // ---- Pictures ----------------------------------------------------------------------------------------------------

    private fun pictures(): List<ParityCase> = buildList {
        val r = SplitMix(67_201)
        val sizes = listOf(800 to 600, 1568 to 733, 1568 to 734, 1569 to 10, 10 to 1569, 4000 to 3000, 1080 to 2400, 1072 to 1072, 1073 to 1073, 1 to 90_000, 90_000 to 1, 0 to 5, 5 to 0, -4 to 9, 2147483647 to 2147483647, 1 to 1, 27 to 14, 15 to 25, 0 to 5000, 5000 to 0, -3 to 9000, 9000 to -1, 1600 to 100, 100 to 1700) + List(120) { 1 + r.below(6000) to 1 + r.below(6000) }
        add(case("sizes", "sizes", "of" to steps(sizes.map { listOf(it.first, it.second) }), expect = words(sizes.map { (w, h) -> "${PictureFit.size(w, h)} ${PictureFit.tokens(w, h)}" })))
        val kept = listOf(true to 400_000, true to 1_500_000, true to 1_500_001, true to null, false to 10)
        add(case("kept a PNG", "kept", "of" to steps(kept.map { listOf(it.first, it.second ?: "-") }), expect = words(kept.map { PictureFit.keepsPng(it.first, it.second) })))
        val files = listOf("x.jpg" to "89 50 4e 47", "x.jpg" to "89 50 4e", "x.png" to "ff d8 ff", "x.png" to "ff d8", "x.PNG" to "", "x.WebP" to "00", "x.webp" to "89 51 00 00", "png" to "", ".png" to "", "x.png.gif" to "", "\u00e9.png" to "", "x.p\u0144g" to "", "" to "ff d9 ff 00", "x" to "89 50 00 00 00")
        add(case("types", "types", "of" to steps(files.map { listOf(it.first, it.second) }), expect = words(files.map { (n, b) -> PictureFit.mime(n, b.split(' ').filter { it.isNotEmpty() }.map { it.toInt(16).toByte() }.toByteArray()) })))
        val models = Providers.all.flatMap { it.prefer + it.presetModels }.distinct() + listOf("", "GPT-4O-mini", "gpt-3.5-turbo", "o3-mini-vision", "o1-mini", "o3", "o4-mini", "llava:7b", "LLAMA3:8B", "llama3.2-vision", "llama-3.1-vision", "gpt-oss:20b", "qwen2.5-coder-vl", "qwen2.5-vl:7b", "deepseek-v3", "some-new-model", "pixtral", "mixtral", "phi-4-multimodal", "granite-vision", "grok-4", "vl", "-vl", "moondream2")
        val who = listOf("anthropic", "claude-code", "gemini", "codex", "openai", "ollama", "")
        add(case("whether a model sees", "sight", "providers" to words(who), "models" to words(models), expect = words(who.flatMap { w -> models.map { Vision.of(w, it) } })))
        val errors = listOf("This model does not support image input", "Rate limit reached", "Unsupported: IMAGE_URL", "vision is not enabled", "image too large", "cannot", "no endpoints for multimodal", "invalid image", "unknown vision", "") + shortened(listOf("image", "vision", "multimodal", "image_url")).map { "$it: not supported" } + shortened(listOf("not support", "unsupported", "does not support", "cannot", "invalid", "unknown", "not enabled", "no endpoints")).map { "image $it" }
        add(case("refusals of a picture", "refused", "of" to words(errors), expect = words(errors.map { Vision.refused(it) } + Vision.REFUSED)))
        add(case("a picture's numbers", "numbers", expect = words(listOf(PictureFit.LONG_SIDE, PictureFit.PIXELS, PictureFit.MOST, PictureFit.PNG_BYTES, PictureFit.JPEG_QUALITY))))

        val index = CardIndex.build(ParityWorldPages.cards)
        val names = index.cards.map { it.name }
        val lines = names.map { listOf(it, 1, "-") } + listOf(
            listOf("pond newt", 3, "main"), listOf("Pond Nevvt", 3, "main"), listOf("P0nd Heron", 2, "-"), listOf("[[Reed Otter]]", 1, "side"), listOf("[[ Reed 0tter ]]", 1, "-"), listOf("[[]]", 1, "-"), listOf("", 1, "-"), listOf("  ", 0, "-"), listOf("Marsh Lantem", 1, "extra"), listOf("Marsh Lan", 2, "-"), listOf("Bell & Candle", 1, "-"), listOf("Bell and Candle the Quiet Pair", 1, "-"),
            listOf("The Kettle Dragon", 3, "main"), listOf("Pond", 1, "-"), listOf("Marsh", 2, "-"), listOf("Quiet", 1, "-"), listOf("xxxxxxxx", 1, "-"), listOf("900001003", 1, "-"), listOf("3x Pond Newt", 1, "-"), listOf("2 Reed Knight", 5, "-"), listOf("7 Reed Fsh", 1, "-"), listOf("Reed", -2, "a [b]"), listOf("Reed Dncr", 1, "-"), listOf("Pond Wrdn", 1, "-"), listOf("Qiet Bll", 1, "-"),
        )
        val shaken = ParityStir.texts("a name read", names, listOf("Pond", "Reed", "0", "l", "rn", " ", "&", ",", "[[", "]]", "3x ", "(", "Marsh")).map { listOf(it, 1 + it.length % 3, if (it.length % 2 == 0) "-" else "main") } +
            names.flatMap { n -> listOf(n.removeRange(n.length / 2, n.length / 2 + 1), n + "s", n.dropLast(1), n.replaceFirst('e', 'c').replaceFirst('n', 'm')) }.map { listOf(it, 1, "-") }
        for ((i, some) in (lines + shaken).chunked(25).withIndex()) add(case("names read $i", "read", "of" to steps(some), expect = run {
            val read = ReadCards.resolve(some.map { ReadCards.Read("${it[0]}", it[1] as Int, opt(it[2])) }, index)
            words(read.map { "${it.card?.name} ${it.sureness} ${it.nearest} ${it.sure}" } + ReadCards.describe(read))
        }))
        add(case("nothing read", "read", "of" to steps(emptyList()), expect = words(listOf(ReadCards.describe(emptyList())))))
    }

    // ---- A video -----------------------------------------------------------------------------------------------------

    private fun video(): List<ParityCase> = buildList {
        val id = "aB3_-xYz901"
        val links = listOf(
            "https://www.youtube.com/watch?v=$id", "https://youtube.com/watch?feature=shared&v=$id&t=42", "https://m.youtube.com/watch?v=$id", "https://youtu.be/$id?si=abc", "https://www.youtube.com/shorts/$id", "https://www.youtube.com/embed/$id", "https://www.youtube.com/live/$id?si=x", "https://www.youtube-nocookie.com/embed/$id", "https://www.youtube.com/v/$id", "watch this: youtu.be/$id", "  youtu.be/$id  ",
            "https://example.org/watch?v=$id", "https://www.youtube.com/watch?v=short", "https://www.youtube.com/watch?x=1#v=$id", "https://www.youtube.com/watch?av=$id", "https://www.youtube.com/watch?a=1&&v=$id", "https://www.youtube.com/watch?&v=$id", "https://YOUTU.be/$id", "youtu.be/", "", "https://www.youtube.com/watch?v=${id}more", "https://www.youtube.com/watch?v=first-vid01&v=$id", "youtu.be/other-vid02 youtube.com/v/$id",
        )
        val shaken = ParityStir.texts("a video's address", links, listOf("youtu.be/", "youtube.com/", "watch?", "v=", "&", "#", "embed/", "shorts/", id, "?", "a"))
        for ((i, some) in (links + shaken).chunked(40).withIndex()) add(case("addresses $i", "ids", "of" to words(some), expect = words(some.map { YouTube.id(it) })))
        add(case("a video's places", "places", "id" to p(id), expect = words(listOf(YouTube.watch(id), YouTube.thumbnail(id), YouTube.oembed(id), GeminiVideo.BASE, GeminiVideo.FALLBACK_MODEL))))
        val titles = listOf("""{"title":"A deck of the pond","author_name":"Someone","type":"video"}""", """{"title":"Alone"}""", """{"title":7,"author_name":null}""", """{"title":null}""", """{"author_name":"x"}""", """{"title":{"a":1}}""", """{"title":"x","author_name":[1]}""", "Not Found", "[]", "", "{\"title\":\"\"}", "{title:\"A key without quotes\"}")
        for ((i, some) in (titles + ParityStir.documents("a video's title", titles.filter { it.startsWith("{") })).chunked(20).withIndex()) add(case("titles $i", "titles", "of" to words(some), expect = words(some.map { YouTube.titleOf(it) })))
        val briefs = listOf(listOf("-", "-"), listOf("A deck \"of\" the pond", "-"), listOf("-", " the side deck\n"), listOf("T", "  "), listOf("", ""))
        add(case("what it is asked", "briefs", "of" to steps(briefs), expect = words(briefs.map { (t, f) -> GeminiVideo.brief(opt(t), opt(f)) } + GeminiVideo.request(YouTube.watch(id), "a \"brief\"\n\u2014 \u2603"))))
        val said = { parts: String, more: String -> """{"candidates":[{"content":{"parts":[$parts]}$more}]}""" }
        val answers = listOf(
            200 to said("""{"text":"DECKLIST:\n3 x Pond Newt"},{"text":"\nPLAN: wait "}""", ""","finishReason":"STOP""""), 200 to said("""{"text":"DECKLIST"}""", ""","finishReason":"MAX_TOKENS""""), 200 to said("""{"text":"x"}""", ""","finishReason":"RECITATION""""), 200 to said("""{"text":"x"}""", ""), 200 to said("""{"text":" \n"},{"data":1},7,{"text":null}""", ""","finishReason":"SAFETY""""), 200 to said("", ""),
            200 to """{"candidates":[{"finishReason":"SAFETY"}]}""", 200 to """{"candidates":[]}""", 200 to """{"candidates":[7]}""", 200 to """{"candidates":{}}""", 200 to "{}", 200 to "not json", 200 to "[]", 299 to said("""{"text":7}""", ""), 300 to said("""{"text":"x"}""", ""), 199 to "", 500 to "<html>${"broken ".repeat(60)}", 200 to """{"candidates":[{"content":{"parts":{"text":"x"}}}]}""", 200 to """{"candidates":[{"content":7}]}""",
            400 to """{"error":{"code":400,"message":"API key not valid. Please pass a valid API key."}}""", 401 to """{"error":{"message":"no"}}""", 403 to """{"error":{"code":403,"message":"The video is Private"}}""", 403 to """{"error":{"code":403,"message":"No PERMISSION here"}}""", 403 to """{"error":{"code":403,"message":"blocked"}}""", 429 to """{"error":{"code":429,"message":"exhausted"}}""", 404 to """{"error":{"code":404,"message":"gone"}}""", 400 to """{"error":{"code":400,"message":"no permission"}}""", 500 to """{"error":{"code":500,"message":"a private matter"}}""", 200 to """{"error":{"code":"429"}}""", 200 to """{"error":{"code":1.5,"message":""}}""", 200 to """{"error":{}}""", 200 to """{"error":7,"candidates":[{"content":{"parts":[{"text":"x"}]}}]}""", 503 to """{"error":{"code":"x","message":null}}""", 400 to """{"error":{"code":400,"message":"API ke not valid"}}""", 403 to """{"error":{"code":403,"message":"a privat video"}}""", 403 to """{"error":{"code":403,"message":"no permissio"}}""", 200 to """{"candidates":[{"content":{"parts":[{"text":"the first"}]}},{"content":{"parts":[{"text":"the second"}]}}]}""",
            200 to """{candidates:[{"content":{"parts":[{"text":"x"}]}}]}""", 403 to """{error:{"code":403,"message":"private"}}""",
        )
        fun read(status: Int, body: String) = GeminiVideo.read(status, body).fold({ "said $it" }, { "refused ${it.message}" })
        val stirred = ParityStir.documents("a watched video", answers.map { it.second }.filter { it.startsWith("{\"") }).mapIndexed { i, b -> listOf(200, 200, 403, 429, 500)[i % 5] to b }
        for ((i, some) in (answers + stirred).chunked(16).withIndex()) add(case("answers $i", "read", "of" to steps(some.map { listOf(it.first, it.second) }), expect = words(some.map { read(it.first, it.second) })))
        fun model(name: String, vararg methods: String) = """{"name":"$name","supportedGenerationMethods":[${methods.joinToString { "\"$it\"" }}]}"""
        fun list(vararg models: String) = """{"models":[${models.joinToString()}]}"""
        val g = "generateContent"
        val lists = listOf(
            list(model("models/gemini-2.5-pro", g), model("models/gemini-2.5-flash", g), model("models/gemini-3-flash-preview", g), model("models/gemini-3-flash", g), model("models/gemini-3-flash-lite", g), model("models/gemini-3-flash-image", g), model("models/text-embedding-004", "embedContent")), list(model("models/gemini-2.5-pro", g)), list(model("models/gemini-9-flash", "embedContent")), list(model("models/gemini-9-flash")),
            list(model("gemini-exp-1206", g), model("gemini-flash", g)), list(model("gemini-3-flash-001", g), model("gemini-3-flash", g), model("gemini-3.0-flash", g)), list("""{"name":"models/gemini-1-flash"}""", "7", """{"supportedGenerationMethods":["generateContent"]}""", """{"name":"models/gemini-10-pro","supportedGenerationMethods":"x"}"""), list(model("gemma-3", g)), list(model("gemini-9.1-flash-exp", g), model("gemini-9.1-flash-longer-name", g)), list(model("gemini-9.2-flash-preview", g), model("gemini-9.2-flash-the-finished-one", g)), "nonsense", "{}", "[]", """{"models":{}}""", """{"models":[]}""", list(model("models/models/gemini-4-flash", g), model("models/gemini-3-pro-tts", g), model("models/gemini-2-exp", g)),
            list(model("gemini-9-flash", g), model("gemini-10-flash", g)), list(model("gemini-3.1-flash", g), model("gemini-3.15-flash", g)), list(model("gemini-exp-gemini-9-flash", g), model("gemini-4-flash", g)), list(model("gemini-3-flash", g), model("gemini-3.-flash", g)), list(model("gemini4-flash", g)), list(model("gemini-9.9-flas", g), model("gemini-3-flash", g)), list(model("gemini-3-pro", g), model("gemini-2-pro", g)), list(model("gemini-9.3-flash-previe", g), model("gemini-9.3-flash-longer-name", g)), list(model("gemini-9.3-flash-ex", g), model("gemini-9.3-flash-longer-name", g)),
            """{models:[{"name":"models/gemini-3-flash"}]}""",
        )
        for ((i, some) in (lists + ParityStir.documents("a key's models", lists.filter { it.startsWith("{\"models\":[{") })).chunked(20).withIndex()) add(case("which model watches $i", "pick", "of" to words(some), expect = words(some.map { GeminiVideo.pick(it) })))
    }

    // ---- The advisor -------------------------------------------------------------------------------------------------

    private fun usage(w: List<Any>) = Usage((w[0] as Number).toLong(), (w[1] as Number).toLong(), (w[2] as Number).toLong(), (w[3] as Number).toLong(), opt(w[4])?.toDouble(), (w[5] as Number).toLong())

    private fun advisor(): List<ParityCase> = buildList {
        val r = SplitMix(67_301)
        val ids = Advisor.PAIRS.keys.toList()
        add(case("the pairs", "pairs", expect = words(Advisor.PAIRS.map { (e, a) -> "$e $a" } + Advisor.NEVER.toList() + listOf(Advisor.TYPE, Advisor.NAME, Advisor.BETA, Advisor.PROVIDER, Advisor.ITERATION))))
        val named = ids.take(3).flatMap { listOf(it, "$it[1m]", "$it-20260101", " $it-20260101[1m] ", "$it-2026010", "${it.uppercase()}") } + listOf("", " ", "[1m]", "x-12345678", "x-12345678-y", "-12345678", "x-123456789", "x-12345678\n[1m]")
        add(case("names as the table has them", "base", "of" to words(named), expect = words(named.map { Advisor.base(it) } + named.flatMap { a -> named.take(8).map { b -> Advisor.valid(a, b) } })))
        val modes = listOf("chat", "tune") + Advisor.NEVER + listOf("", "agent ")
        val models = ids + listOf("", " ", "nobody", "claude-opus-4-1") + ids.take(4).map { "$it[1m]" }
        val asked = List(420) { i ->
            val e = models[r.below(models.size)]
            val a = Advisor.PAIRS[Advisor.base(e)]?.let { it[r.below(it.size)] }?.takeIf { r.below(4) > 0 } ?: models[r.below(models.size)]
            listOf(if (i % 11 == 0) "openai" else "anthropic", e, if (r.below(6) == 0) "" else if (r.below(9) == 0) " $a " else a, if (r.below(3) > 0) "-" else if (r.below(5) == 0) " " else models[r.below(models.size)], modes[if (r.below(4) > 0) 0 else r.below(modes.size)], r.below(3) == 0, listOf("all", "all", "all", "opus", "none")[r.below(5)])
        }
        fun priced(w: Any): (String) -> Boolean = { m -> when (w) { "all" -> true; "none" -> false; else -> "opus" in m } }
        for ((i, some) in asked.chunked(70).withIndex()) add(case("offered $i", "offer", "of" to steps(some), expect = words(some.flatMap { w ->
            val (who, e, chosen, used, mode) = w.map { "$it" }
            listOf(Advisor.offer(who, e, chosen, opt(used), mode, w[5] as Boolean, priced(w[6])), Advisor.refusal(who, e, chosen, priced(w[6])), Advisor.choices(who, e, priced(w[6])))
        })))
        fun used(cost: Boolean): List<Any> = listOf(r.below(300_000), r.below(9000), r.below(90_000), r.below(5000), if (cost) r.below(900) / 100.0 else "-", if (r.below(3) == 0) r.below(500) else 0)
        val folds = List(60) { i ->
            val own = models[r.below(models.size)]
            Triple(listOf(if (i % 9 == 0) "nobody" else "anthropic", own), used(i % 5 == 0), List(r.below(4)) { listOf<Any>(models[r.below(ids.size + 2)]) + used(r.below(4) == 0) })
        } + Triple(listOf("anthropic", ids[0]), listOf<Any>(Long.MAX_VALUE, 1, 5, 0, "-", 0), listOf(listOf<Any>(ids[1], Long.MAX_VALUE, 9, 9, 9, "-", 9)))
        folds.forEachIndexed { i, (who, own, calls) ->
            add(case("a round's use $i", "fold", "who" to words(who), "own" to words(own), "calls" to steps(calls), expect = p(Advisor.fold(who[0], who[1], usage(own), calls.map { Advisor.Iteration("${it[0]}", usage(it.drop(1))) }))))
        }
    }

    // ---- Saves in their order ----------------------------------------------------------------------------------------

    /** A thread that runs what waits for it only when told to. */
    private class Hand : CoroutineDispatcher() {
        private val waiting = ArrayDeque<Runnable>()
        override fun dispatch(context: CoroutineContext, block: Runnable) { waiting.addLast(block) }
        fun turn() { while (waiting.isNotEmpty()) waiting.removeFirst().run() }
    }

    private fun writes(): List<ParityCase> = buildList {
        for (run in 1..24) {
            val r = SplitMix(67_400L + run)
            val keys = listOf("a", "b", "c", "d")
            val made = List(60) { i ->
                when (r.below(12)) { in 0..5 -> listOf("put", keys[r.below(4)], if (r.below(6) == 0) "null" else "v$i"); 6 -> listOf("drop", keys[r.below(4)]); 7 -> if (r.below(4) == 0) listOf("drop-all") else listOf("turn"); else -> listOf("turn") }
            } + List(6) { listOf("turn") }
            val main = Hand()
            val disk = Hand()
            val written = mutableListOf<String>()
            val w = LatestWrites<String, String?>(CoroutineScope(main), disk) { k, v -> written += "$k=$v"; if (v == "v7") error("the disk is full") }
            add(case("saves $run", "saves", "steps" to steps(made), expect = words(made.map { s ->
                when (s[0]) { "put" -> w.put(s[1], s[2].takeIf { it != "null" }); "drop" -> w.drop(s[1]); "drop-all" -> w.dropAll(); else -> { disk.turn(); main.turn() } }
                keys.joinToString(" ") { "${w.has(it)}:${w.pending(it)}" } + " | " + written.joinToString(" ")
            })))
        }
    }
}
