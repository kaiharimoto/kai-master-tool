package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.web.SearchResults
import com.kaiharimoto.mastertool.core.ai.web.UrlGuard
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.case
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.words
import io.ktor.http.URLBuilder
import io.ktor.http.takeFrom
import kotlinx.serialization.json.JsonPrimitive

/*
 * R6.7b's lanes of what is logic in reaching the web. `web-search`: DuckDuckGo's page read (`SearchResults`). `web-hops`:
 * where a redirect leads, which `UrlGuard.get` works out before it asks `refusal` of it. Every page and address is made up.
 */
internal object ParityAiReach {
    fun lanes(): List<ParityLane> = ParityTables.light(listOf(
        ParityLane("web-search", "com.kaiharimoto.mastertool.core.ai.web.SearchResults", search()),
        ParityLane("web-hops", "com.kaiharimoto.mastertool.core.ai.web.UrlGuard: get's next address", hops()),
    ))

    private fun p(x: Any?) = JsonPrimitive("$x")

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
