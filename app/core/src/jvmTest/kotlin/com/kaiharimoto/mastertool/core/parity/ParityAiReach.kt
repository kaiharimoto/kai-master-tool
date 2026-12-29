package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.check.FactCheck
import com.kaiharimoto.mastertool.core.ai.web.HtmlText
import com.kaiharimoto.mastertool.core.ai.web.SearchResults
import com.kaiharimoto.mastertool.core.ai.web.UrlGuard
import com.kaiharimoto.mastertool.core.duel.DuelPrefs
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.case
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.words
import io.ktor.http.URLBuilder
import io.ktor.http.takeFrom
import kotlinx.serialization.json.JsonPrimitive

/*
 * R6.7b's lanes of what is logic in reaching the web. `web-search`: DuckDuckGo's page read (`SearchResults`). `web-text`:
 * a page as the words on it (`HtmlText`). `web-hops`:
 * where a redirect leads, which `UrlGuard.get` works out before it asks `refusal` of it. Every page and address is made up.
 */
internal object ParityAiReach {
    fun lanes(): List<ParityLane> = ParityTables.light(listOf(
        ParityLane("web-search", "com.kaiharimoto.mastertool.core.ai.web.SearchResults", search()),
        ParityLane("web-text", "com.kaiharimoto.mastertool.core.ai.web.HtmlText: text, title, truncate", texts()),
        ParityLane("web-hops", "com.kaiharimoto.mastertool.core.ai.web.UrlGuard: get's next address", hops()),
        ParityLane("ai-strength", "com.kaiharimoto.mastertool.core.duel.DuelPrefs: effort, steps", strengths()),
        ParityLane("fact-check", "com.kaiharimoto.mastertool.core.ai.check.FactCheck", checks()),
    ))

    private fun p(x: Any?) = JsonPrimitive("$x")

    // ---- How hard Ai plays at the table ------------------------------------------------------------------------------

    /** Every choice of efforts a provider could offer, in its order, turned round, and with words of its own. */
    private fun strengths(): List<ParityCase> {
        val ladder = listOf("low", "medium", "high", "xhigh", "max")
        val offered = (0 until 32).map { bits -> ladder.filterIndexed { i, _ -> bits shr i and 1 == 1 } }.flatMap { listOf(it, it.reversed()) } + listOf(listOf("made-up"), listOf("made-up", "medium"), listOf("LOW", ""))
        return listOf(DuelPrefs.FAST, DuelPrefs.STRONG, DuelPrefs.MAX, "", "made-up").map { s ->
            case("strength '$s'", "strength", "strength" to p(s), "offered" to words(offered.map { it.joinToString(",") }), expect = words(offered.map { DuelPrefs.effort(s, it, "fallback") } + listOf(0, 1, 24).map { DuelPrefs.steps(s, it) }))
        }
    }

    // ---- An answer checked -------------------------------------------------------------------------------------------

    private fun flat(c: FactCheck.Claim): List<Any?> = listOf(c.claim.encodeToByteArray().decodeToString(), c.verdict, c.correction, c.source, c.kind, c.checked)

    /** One pass, whole: what is worth it, what the checker is told, what it said, what of that stands and what is said of it. */
    private fun pass(name: String, reply: String, said: String, looked: List<String>, cards: List<String>, calculated: List<String>): ParityCase {
        val named = cards.chunked(2).filter { it.size == 2 }.map { it[0] to it[1] }
        val claims = FactCheck.parse(said)
        val stand = FactCheck.ground(claims, looked, named.map { it.second }, calculated)
        // One a pass before never reached, as an unfinished one is handed them.
        val some = stand.mapIndexed { i, c -> if (i % 3 == 2) c.copy(checked = false) else c }
        val left = FactCheck.unfinished(reply, some)
        val checks = listOf(FactCheck.Check(1, claims), FactCheck.Check(1, stand), FactCheck.Check(1, left, complete = false), FactCheck.Check(1, some, complete = false), FactCheck.Check(1, left.filter { !it.checked }, complete = false), FactCheck.Check(1, stand.filter { it.opinion }))
        // The same answer, twice asked for and once to a button's words, with nothing to check it (B1397).
        val turns = listOf(ChatTurn.user("Why?"), ChatTurn.assistant(reply), ChatTurn.user("Go on.").copy(by = "app:cue"), ChatTurn.assistant("Yes."), ChatTurn.assistant(reply), ChatTurn.user("And?"), ChatTurn.assistant(reply))
        val none = listOf(false, true).flatMap { table -> listOf(false, true).map { FactCheck.notRun(turns, checks.take(1), running = it, table = table) } + listOf(FactCheck.notRun(turns, emptyList(), running = false, table = table)) }
        return case(name, "pass", "reply" to p(reply), "said" to p(said), "looked" to words(looked), "cards" to words(cards), "calculated" to words(calculated), expect = words(
            listOf(FactCheck.worthChecking(reply), FactCheck.worthCheckingCoach(reply), FactCheck.brief(reply, named).encodeToByteArray().decodeToString()) + (claims + stand + left + FactCheck.unreadable(said)).flatMap(::flat) +
                checks.flatMap { listOf(FactCheck.summary(it), FactCheck.summary(it, FactCheck.AGAINST_TABLE), FactCheck.correction(it), FactCheck.correction(it, table = true)) } +
                none.map { all -> all.joinToString(" ") { "${it.turn} ${it.notRun} ${FactCheck.summary(it)}" } },
        ))
    }

    private val sentences = listOf(
        "Open [[Pond Newt]] first.", "It is seen 34% of the time.", "- About 1 in 4 hands hold [[Pond Heron]]!", "| [[Reed]] | 18% |", "|---|---|", "Play it before you set anything.", "Have fun!", "## Odds: 0.742", "short 5%", "You should chain it: they cannot respond once per turn.", "Special Summon and attack, it is lethal.", "", " ", "\u2003* > # led 12.5 % of it |", "[[Pond Newt]] and [[ pond heron ]] together", "Is it 34%? It is 34%.", "a.b 5% of them", "Then.[[Reed]] is not a new one", "caf\u00e9 \ud835\udd52 [[Caf\u00e9]] of it", "The \u0130 of 7 out of 10 hands", "Better the best instead, a mistake", "[[]] is no card at all", "[[a]b]] nor is this one 3 in 2", "Only 5% now.\n", "Only 5% now\n", "Only 5% now!!", "1 Out Of 3 hands hold it.",
    )
    private val said = listOf(
        "{\"claim\": \"It is seen 34% of the time\", \"verdict\": \"ok\", \"source\": \"hand_odds\"}", "{\"claim\":\"Pond Newt is a Level 1\",\"verdict\":\"Correct\"}", "{\"claim\":\"[[Pond Newt]]\",\"verdict\":\"VERIFIED\",\"kind\":\"Opinion\"}", "{\"claim\":\"1 in 4 hands\",\"verdict\":\"true\",\"kind\":\"fact\"}", "{\"claim\":\"It attacks twice\",\"verdict\":\" Wrong \",\"correction\":\"once\",\"source\":\"card_info\"}", "{\"claim\":\"18%\",\"verdict\":\"incorrect\",\"correction\":\" \"}", "{\"claim\":\"x\",\"verdict\":false,\"source\":3.50}", "{\"claim\":\"They hold a trap\",\"verdict\":\"wrong\",\"kind\":\"opinion\"}", "{\"claim\":\"maybe\",\"verdict\":\"maybe\"}", "{\"verdict\":\"ok\"}", "{\"claim\":\" \"}", "{\"claim\":null}", "{\"claim\":{\"a\":1}}", "{\"claim\":12,\"verdict\":true}", "7", "null", "[]", "{claim: bare, verdict: ok}", "{\"claim\":\"1 out of 3 hands\",\"verdict\":\"ok\"}", "{\"claim\":\"pond newt and pond heron\",\"verdict\":\"ok\"}", "{\"claim\":\"Pond Heron is a Level 2\",\"verdict\":\"verified\"}", "{\"claim\":\"0.742 and 5%\",\"verdict\":\"ok\"}", "{\"claim\":\"\\u0130 of pond newt\",\"verdict\":\"\u212aind\"}",
    )
    private val lookups = listOf("34% of hands", "1 in 4", "{\"p\": 0.742, \"copies\": 5}", "nothing of it", "Pond Newt: draws 18% more", "", "33.6%")
    private val sums = listOf("5", "0.25", "34.02", "no number")

    private fun checks(): List<ParityCase> = buildList {
        val r = SplitMix(67_604)
        fun claims(some: List<String>) = "{\"claims\": [${some.joinToString(", ")}]}"
        add(case("what a checker is told", "words", expect = words(listOf(FactCheck.CHECKER, FactCheck.DUEL_CHECKER).map(ParityWorldDesk::sha) + listOf(FactCheck.CHECKER.length, FactCheck.DUEL_CHECKER.length, FactCheck.UNCHECKED, FactCheck.UNCHECKED_MAX, FactCheck.LOOK.joinToString(","), FactCheck.DUEL_LOOK.joinToString(",")))))
        for ((i, s) in sentences.withIndex()) add(pass("a sentence $i", s + " It is said again at some length, so that whoever reads it has more than a hundred and twenty letters of it in all, as is asked.", claims(said.take(2)), lookups.take(1), emptyList(), emptyList()))
        for ((i, s) in said.withIndex()) add(pass("a claim $i", sentences.take(10).joinToString(" "), claims(listOf(s)), listOf(lookups[i % lookups.size]), listOf("Pond Newt", "Draw\n1 card."), listOf(sums[i % sums.size])))
        val odd = listOf("", " ", "no json here", "{broken", "{}", "{\"claims\": []}", "{\"claims\":[]}", "{\"claims\" :\n[ ]", "{\"claims\": {}}", "{\"claims\": [", "} {", "Here is my check:\n```json\n${claims(said.take(4))}\n```\nDone.", claims(said.take(4)) + " {", claims(List(25) { "{\"claim\":\"c$it\",\"verdict\":\"ok\"}" }), "{'claims': []}", "{\"claims\": [], \"claims\": [{\"claim\":\"last\"}]}")
        for ((i, s) in odd.withIndex()) add(pass("an answer $i", sentences.take(6).joinToString("\n"), s, emptyList(), emptyList(), emptyList()))
        for (n in listOf(11, 12, 13, 14, 20)) add(pass("a long answer $n", (1..n).joinToString(" ") { "Draw [[Card $it]] on turn $it." }, "", emptyList(), emptyList(), emptyList()))
        for (n in listOf(118, 119, 120, 121)) add(pass("of $n letters", "[[Reed]] better best".padEnd(n, 'x'), "", emptyList(), emptyList(), emptyList()))
        add(pass("two words of the table", "It is better to attack".padEnd(130, 'x'), "", emptyList(), emptyList(), emptyList()))
        for (n in 237..241) add(pass("a sentence cut $n", "5% " + "x".repeat(n - 3) + "\ud835\udd52y", "", emptyList(), listOf("Long", "x".repeat(n + 659) + "\ud835\udd52y", "No text"), emptyList()))
        add(pass("many cards", "x", "", emptyList(), (1..14).flatMap { listOf("Card $it", "Text $it") }, emptyList()))
        fun some(r: SplitMix, of: List<String>, most: Int) = List(r.below(most + 1)) { of[r.below(of.size)] }
        fun made(name: String, r: SplitMix) = pass(name, some(r, sentences, 14).joinToString(listOf(" ", "\n", " \r\n")[r.below(3)]), claims(some(r, said, 6)), some(r, lookups, 3), some(r, sentences, 4), some(r, sums, 2))
        repeat(80) { add(made("made up $it", r)) }
        val shaken = ParityStir.texts("an answer checked", listOf(sentences.joinToString(" "), claims(said)) + odd, listOf("[[", "]]", "5%", " in ", "\"", "{", "}", "[", ",", ". ", "\n", "|", "opinion", "claims"))
        for ((i, s) in shaken.withIndex()) add(pass("shaken $i", s, s, listOf(s), emptyList(), listOf(s)))
        addAll(ParityStir.made("a pass") { i, own -> listOf(made("drawn $i", own)) })
    }

    // ---- A search's page ---------------------------------------------------------------------------------------------

    private val hrefs = listOf(
        "//duckduckgo.com/l/?uddg=https%3A%2F%2Fexample.org%2Fpond%2Dnewt&amp;rut=6a4f", "//duckduckgo.com/l/?rut=1&amp;uddg=https%3A%2F%2Fexample.org%2Fb%3Fc%3Dd%26e%3D2", "/l/?uddg=http%3A%2F%2Fexample.org%2F%E8%9B%87", "//duckduckgo.com/l/?rut=1", "//duckduckgo.com/l/", "//example.org/plain", "https://example.org/x?a=1&amp;b=2", "http://example.org", "/html/?q=next", "", " https://example.org/led ",
        "https://duckduckgo.com/y.js?ad_domain=example.org", "https://duckduckgo.com/y.js", "https://example.org/?ad_domain=x", "javascript:alert(1)", "//duckduckgo.com/l/?uddg=", "//duckduckgo.com/l/?xuddg=a&uddg=b", "HTTPS://example.org", "https://duckduckgo.com/l/?uddg=%zz%4", "&#47;&#47;example.org/coded",
    )
    private val titles = listOf("Pond Newt - a guide", "<b>Pond</b> Newt &amp; friends", "  two\n  lines ", "", "<b></b>", "&nbsp;", "caf\u00e9 \ud835\udd52 &#8212; x", "a < b", "\u2003led\u2003", "a <a href=x>within</a> it")
    private val snippets = listOf(
        "<a class=\"result__snippet\" href=\"//x\">What the <b>newt</b> does &hellip;</a>", "<div class=\"result__snippet\">In a <i>div</i>\n here.</div>", "<DIV CLASS='a result__snippet b'>Upper</DIV> more </div>", "<span class=result__snippet>bare</span>", "<p>no class</p>", "", "<a class=\"result__snippet\">never closed", "<a class=\"result__snippetx\">another</a><i class=\"\tresult__snippet\n\">tabbed</i>", "<!-- class=\"result__snippet\" --> after </ x", "< class=\"result__snippet\">odd</>", "<a class=\"result__snippet\"",
    )

    private fun anchor(href: String, title: String, how: Int): String = when (how) {
        0 -> "<a rel=\"nofollow\" class=\"result__a\" href=\"$href\">$title</a>"
        1 -> "<a href='$href' class='x result__a'>$title</a>"
        2 -> "<a\nclass=result__a\thref=$href>$title</a>"
        3 -> "<a CLASS = \"result__a\" HREF = \"$href\">$title"
        4 -> "<a class=\"result__a\">$title</a>"
        5 -> "<abbr class=\"result__a\" href=\"$href\">$title</abbr>"
        6 -> "<a cla\u017fs=\"result__a\" data-href=\"no\" href=\"$href\">$title</a>"
        else -> "<a class=\"result__url\" href=\"$href\">$title</a>"
    }

    private fun page(r: SplitMix): String = buildString {
        append(listOf("", "<html><body><a name=\"top\"></a>", "text > ")[r.below(3)])
        repeat(r.below(6)) {
            append(listOf("<div class=\"result web-result\">", "<div class=\"result result--ad\">", "<div>")[if (r.below(4) == 0) 1 else r.below(2) * 2])
            append(anchor(hrefs[r.below(hrefs.size)], titles[r.below(titles.size)], if (r.below(2) == 0) 0 else r.below(8)))
            append(snippets[r.below(snippets.size)])
            append(listOf("</div>", "\n", "")[r.below(3)])
        }
    }

    private fun search(): List<ParityCase> = buildList {
        val r = SplitMix(67_601)
        fun one(name: String, page: String, limit: Int = 8) = add(case(name, "page", "page" to p(page), "limit" to p(limit), expect = words(SearchResults.duckDuckGo(page, limit).flatMap { listOf(it.title, it.url, it.snippet) } + SearchResults.blocked(page))))
        for ((i, h) in hrefs.withIndex()) one("an address $i", anchor(h, "Newt", 0) + snippets[0])
        for ((i, t) in titles.withIndex()) one("a title $i", anchor(hrefs[0], t, 0) + snippets[1])
        for ((i, s) in snippets.withIndex()) one("what is said of it $i", anchor(hrefs[0], "Newt", 0) + s)
        for (how in 0..7) one("a link written another way $how", "<p>" + anchor(hrefs[0], "Newt", how) + snippets[0] + anchor(hrefs[6], "After", 0))
        for ((i, q) in listOf("", "<a", "<a ", "<a class=\"result__a\"", "<a class=\"result__a\" href=\"//x.example\">", "<div class=\"anomaly-modal__mask\">", "anomaly.js", "anomaly", "<a class=\"result__a\" href=\"//x.example\">Newt</a").withIndex()) one("a page cut short $i", q)
        one("one title at two addresses, one address under two titles", anchor(hrefs[0], "Newt", 0) + anchor(hrefs[6], "Newt", 0) + anchor(hrefs[0], "Heron", 0) + snippets[0])
        val made = List(80) { page(r) }
        for ((i, m) in made.withIndex()) one("a page made up $i", m, listOf(8, 8, 1, 2, 0)[i % 5])
        for ((i, m) in ParityStir.texts("a search's page", made.take(20), listOf("<", ">", "\"", "'", "<a ", "</a>", "class=\"result__a\"", "class=\"result__snippet\"", "href=", "result--ad", "&amp;", " ", "uddg=", "%2F")).withIndex()) one("a page shaken $i", m)
        ParityStir.drawn("a search's page drawn") { page(it) }.forEachIndexed { i, m -> one("a page drawn $i", m) }
        val escaped = listOf("https%3A%2F%2Fa.b%2Fc%20d%3Fe%3Df%26g", "%E8%9B%87%E7%9C%BC", "100% a+b %zz", "", "%", "%4", "%41", "%4\u00e9", "\u00e9%41", "\ud835\udd52", "\ud835\udd52%41", "%E8%9B", "%ff%fe", "%F0%9D%95%92", "%ED%A0%80", "%C0%80", "a%2", "%%41", "%2541", "%aF", "%\uff11\uff11")
        val hrefsToo = hrefs + escaped + ParityStir.texts("an escaped address", escaped + hrefs, listOf("%", "%2F", "%E8", "%9B", "%87", "a", "+", "\u00e9", "&", "?", "//", "uddg=", "duckduckgo.com/l/"))
        for ((i, some) in hrefsToo.chunked(60).withIndex()) add(case("addresses alone $i", "addresses", "of" to words(some), expect = words(some.flatMap { listOf(SearchResults.resolve(it), SearchResults.percentDecode(it)) })))
    }

    // ---- A page's words ------------------------------------------------------------------------------------------------

    private val marks = listOf(
        "<p>", "</p>", "<br>", "<br/>", "<li>", "</li>", "<h1>", "</h1>", "<h2 class=\"a>b\">", "</h2>", "<h3>", "<h4>", "</h4>", "<tr>", "</tr>", "<td>", "</td>", "<th>", "<td></td>", "<div>", "</div>", "<DIV>", "<header>", "<b>", "</b>", "<a href='x>y'>", "</a>", "<table>", "</table>", "<ul>", "</ul>", "<hr>", "<span", "<", ">", "</", "< p>", "<1>", "<!doctype html>", "<?xml?>", "<\u00e9l>",
        "<!-- a <p>hidden</p> -->", "<!--", "-->", "<script>var x = '<p>no</p>';</script>", "<script", "</script>", "<SCRIPT src=x>gone</SCRIPT >", "<style>a{}</style>", "<noscript>on</noscript>", "<svg><title>icon</title></svg>", "<svg><text>drawn</text></svg>", "<title>A page &amp; more</title>", "<title lang=\"en\">Pond</title>", "<title> </title>", "<titles>", "<head><meta><title>In the head</title></head>", "<head/>", "<header>top</header>", "<template>t</template>", "<iframe>", "</iframe>", "<object data=x>o</object>", "<thead>",
        "Pond", " Newt ", "\n  \n", "\t", "&amp;", "&lt;p&gt;", "&nbsp;", "caf\u00e9", "\ud835\udd52", "\u2003", "a  b", "-", "#", "##", "|", " | ", "\u0001", "word word word", "&#10;", "\u0130",
    )

    private fun words(r: SplitMix): String = List(3 + r.below(24)) { marks[r.below(marks.size)] }.joinToString("")

    private fun texts(): List<ParityCase> = buildList {
        val r = SplitMix(67_603)
        // Kotlin throws where a letter that grows as it is made small moves a tag's place past the page's end: such a page is not asked.
        fun read(page: String, most: Int): List<Any?>? = runCatching { listOf<Any?>(HtmlText.text(page, most), HtmlText.title(page)) }.getOrNull()
        fun pages(name: String, some: List<String>, most: Int = 12_000) {
            for ((i, part) in some.filter { read(it, most) != null }.chunked(20).withIndex()) add(case("$name $i", "pages", "of" to words(part), "most" to p(most), expect = words(part.flatMap { read(it, most)!! })))
        }
        pages("one mark", marks.map { "one${it}two" } + marks + marks.map { "$it<p>after</p>" })
        val whole = listOf(
            "<html><head><title>Rulings &amp; more</title><style>body { color: red }</style>\n<script>var x = \"<p>not text</p>\";</script></head>\n<body><header>Site</header><!-- a comment <p>hidden</p> -->\n<script type=\"text/javascript\">document.write('<div>gone</div>');</script>\n<noscript>Enable JavaScript</noscript>\n<svg viewBox=\"0 0 10 10\"><title>icon</title><path d=\"M0 0\"/></svg>\n<p>Kept.</p></body></html>",
            "<h1>Pond</h1><p>A   theme of\n  Level 1 monsters.<br>Second line.</p><h2>Key <em>cards</em></h2><ul>\n<li>Pond Newt</li>\n<li><a href=\"/x\">Pond Heron</a></li></ul><h3>Ratios</h3><table><tr><th>Card</th><th>Copies</th></tr>\n<tr><td>Newt</td><td>3</td></tr><tr><td></td><td>x</td><td></td></tr></table><h4>Small</h4><div>Footer</div>",
            "<title>Pond</title><h1>Pond</h1><p>Body</p>", "<title>Pond</title>" + "x ".repeat(149) + "Pond", "<title>Pond</title>" + "x ".repeat(153) + "Pond", "a < b <i>and</i> c", "<p>open<script>never closed", "<div class=\"a>b\">x</div", "<li></li><li>-</li><h1></h1><p>#</p>end", "<td>a<td>b<tr><td><td>c", "\u0130<script>x</script> after \u0130<p>b", "<title>\n a  page \t of\n\nwords </title><P>x<LI>y</P>", "\u0130\u0130<title>T\u0130tle</title>", "", " ", "<", "<p", "&", "x<!-- a --><!-- b",
        )
        pages("a page", whole)
        pages("made up", List(120) { words(r) })
        pages("shaken pages", ParityStir.texts("a page's words", whole + marks, marks))
        pages("drawn pages", ParityStir.drawn("a page drawn") { words(it) })
        val long = listOf("a".repeat(1500) + " " + "b".repeat(2000), "word ".repeat(700), "x".repeat(3000), "a ${"y".repeat(400)} ".repeat(8), "\ud835\udd52b ".repeat(500), "z".repeat(1700) + " " + "z".repeat(1300), "\u0130 ".repeat(1200), "ab\n".repeat(1000))
        for (most in listOf(2000, 1000, 100, 49, 48, 7, 6, 1, 0)) add(case("cut to $most", "cut", "of" to words(long), "most" to p(most), expect = words(long.map { HtmlText.truncate(it, most).encodeToByteArray().decodeToString() })))
        for (n in listOf(2999, 3000, 3001)) add(case("cut to just $n", "cut", "of" to words(long), "most" to p(n), expect = words(long.map { HtmlText.truncate(it, n).encodeToByteArray().decodeToString() })))
        pages("a page cut", listOf("<title>Pond</title>" + "<p>a line of words</p>".repeat(60)), 300)
    }

    // ---- A page through its redirects --------------------------------------------------------------------------------

    private val places = listOf(
        "https://example.net/b", "http://example.net/b", "https://127.0.0.1/secret", "//example.net/c", "/d", "e/f", "../g", "./h", "?q=1", "#part", "", " ", "https://example.net", "HTTPS://Example.NET/Up", "https://example.net/a b", "https://example.net/\u00e9", "https://example.net/%C3%A9?x=a+b%20c&y", "https://user@pond/", "https://user:word@pond:81/a", "https://a@b:c@pond/", "https://example.net:443/p", "https://example.net:8443/p", "//localhost/x", "//10.0.0.1", "/a/../b", "/a//b/", "..", ".", "https:/example.net/x", "https:example.net", "ftp://example.net/", "file:///etc/x", "javascript:x", "/x?y=https://127.0.0.1/", "x:y", "https://example.net/?", "https://example.net/#", "/p?a=1#f", "https://[::1]/", "https://[::1]:99/", "https://example.net:0/", "https://example.net:+81/", "https://example.net:x/", "https://example.net:70000/", "x1:y", "1x:y", "x y:z", "/a:b", "mailto:x", "mailto:/x", "about:blank", "tel:5", "data:x,y/z", "file://pond/a", "file:/a", "file:a", "file:////a", "file://pond", "https://?x", "https:///", " ?q=1", "\t#p#part", " https://example.net/led ", "https://example.net\\x", "https://example.net\\@10.0.0.1/", "https://10.0.0.1\\@example.net/", "https://example.net?OLD=2&old=3&new", "?a= b & =c&&d&d=1#", "/?", "/p?#x", "/p? #x", "a?b?c#d#e", "WSS://example.net:443/", "/p?=x&y",
        "https://[2606::1]/z", "https://0x7f.1/", "http://127.0.0.1/", "\\\\example.net\\x", "/\\example.net", "///example.net/x", "https://localhost./",
    )

    /** Where a redirect leads, as `UrlGuard.get` works it out. */
    private fun next(at: String, to: String): String = runCatching { URLBuilder(at).takeFrom(to).buildString() }.fold({ it }, { "none" })

    /** What a redirect may be read as: control characters, a pair and its kind are the header's own to refuse. */
    private fun hops(): List<ParityCase> = buildList {
        val from = listOf("https://example.org/a/page?old=1#top", "https://example.org", "https://example.org/", "https://example.org/a/b/", "https://example.org:8443/x y?z", "https://example.org/\u00e9?q=\u00e9")
        for ((k, at) in from.withIndex()) for ((i, some) in places.chunked(12).withIndex()) add(case("from $k, $i", "next", "from" to p(at), "to" to words(some), expect = words(some.map { next(at, it) } + some.map { UrlGuard.refusal(next(at, it)) })))
        val shaken = ParityStir.texts("a redirect", places, listOf("https://", "//", "/", "..", "?", "#", ":", "@", "%20", "%", "+", " ", "a", "example.net", "127.0.0.1", "&", "=", "\\"))
        for ((i, some) in shaken.chunked(40).withIndex()) add(case("shaken redirects $i", "next", "from" to p(from[i % from.size]), "to" to words(some), expect = words(some.map { next(from[i % from.size], it) } + some.map { UrlGuard.refusal(next(from[i % from.size], it)) })))
    }
}
