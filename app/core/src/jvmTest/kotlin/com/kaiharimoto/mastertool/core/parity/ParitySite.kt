package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.site.SiteHead
import com.kaiharimoto.mastertool.core.site.SitePublish
import com.kaiharimoto.mastertool.core.site.SiteState

/*
 * R7.10a, `site-publish`: the person's guide on their own site: the page's head byte for byte, what is written to the
 * repository and over what, what GitHub's answers mean, and what never goes up.
 */
internal object ParitySite {
    fun lanes(): List<ParityLane> {
        val a = Asking()
        head(a)
        addresses(a)
        answers(a)
        files(a)
        state(a)
        return listOf(ParityLane("site-publish", "com.kaiharimoto.mastertool.core.site: SiteHead, SitePublish and SiteState", a.cases))
    }

    private fun head(a: Asking) {
        val titles = listOf("The Fox deck", "Fox & \"Owl\" <3>", "", "\u00e9 \ud83c\udccf 'x'")
        for (t in titles) for (at in listOf("https://guide.test", "https://guide.test//", "http://guide.test", "", "https://a.test/\"x\"&/", "https:/guide.test")) a.ask("the head's tags", "tags", "title" to t, "description" to "How $t plays", "address" to at) { SiteHead.tags(t, "How $t plays", at) }
        val page = "<!doctype html><html><head><meta charset=\"utf-8\"><title>x</title></head><body>\u00e9</body></html>"
        for ((i, p) in listOf(page, page + page, SiteHead.into(page, "a", "b", ""), "<html></html>", "", page + SiteHead.MARK, "<meta charset=\"utf-8\">").withIndex()) a.ask("a page with the tags in it ${i + 1}", "into", "page" to p) { SiteHead.into(p, "The Fox deck", "Foxes", "https://guide.test") }
        val said = listOf("T" to "T", "T" to "", "T" to " ", "T" to "Fox", "" to "")
        a.ask("the line under the title", "description", "of" to said) { said.map { (t, d) -> SiteHead.description(t, d) } }
    }

    private fun addresses(a: Asking) {
        val typed = listOf(
            "someone/guide", " https://github.com/someone/guide.git ", "https://www.github.com/someone/guide/", "http://github.com/someone/guide", "github.com/someone/guide", "www.github.com/someone/guide", "github.com/www.github.com/a", "someone/guide.git/", "https://github.com/someone/guide/tree/main", "", " ", "someone", "some one/guide", "-a/b", "a-/b",
            "a/.", "a/..", "a/...", "a/.b", "a/b_c.d-e", "a/", "/b", "a/b/c", "${"a".repeat(39)}/b", "${"a".repeat(40)}/b", "a/${"b".repeat(100)}", "a/${"b".repeat(101)}", "a/\u00e9", "a/b\n",
        )
        val shaken = typed + ParityStir.texts("repositories", typed, listOf("/", ".", "..", "-", "https://", "github.com/", ".git", " ", "a"))
        a.ask("a repository as it is typed", "repo", "of" to shaken) { shaken.map { SitePublish.repoOf(it).let { r -> listOf(r, SitePublish.repoProblem(r), SitePublish.repoProblem(it)) } } }
        val branches = listOf("main", "", " ", "a/b", "/a", "a/", "a..b", "a b", "a.b_c-d", "x".repeat(200), "x".repeat(201), "..", ".", "\u00e9") + ParityStir.texts("branches", listOf("main", "a/b-c"), listOf("/", "..", " ", "~", "x"))
        a.ask("a branch as it is typed", "branch", "of" to branches) { branches.map(SitePublish::branchProblem) }
        val names = listOf(null, "", "guide.test\n", "\n\n  https://guide.test/x \r\nother.test", "http://guide.test", "https://http://guide.test", "localhost", "a b.test", "a.test/", "caf\u00e9.test", "a_b.test", "/a.test", ".", "-.-", "guide.test:80") + ParityStir.texts("CNAMEs", listOf("guide.test\n", "https://guide.test/x"), listOf("\n", "/", "http://", " ", ".", "\r", "x"))
        a.ask("the site's address from its file", "address", "of" to names) { names.map(SitePublish::addressFrom) }
        a.ask("where it is read, and how it is asked", "asked") {
            listOf(
                SitePublish.shownAt(SiteState(repo = "a/b")), SitePublish.shownAt(SiteState(repo = "a/b", address = " ")), SitePublish.shownAt(SiteState(repo = "a/b", address = "https://guide.test")), SitePublish.contentsUrl("a/b", "index.html"), SitePublish.contentsUrl("a/b", "CNAME", "main"),
                digested(SitePublish.headers("tok").entries.joinToString("\n") { "${it.key}: ${it.value}" }), SitePublish.STATE, SitePublish.TOKEN, SitePublish.PAGE, SitePublish.API, SitePublish.TOKEN_PAGE, SitePublish.TAKE_DOWN, SitePublish.FILES, SiteHead.ASSETS, SiteHead.PICTURE, SiteHead.MARK, SitePublish.PLACEHOLDER,
            )
        }
    }

    private fun answers(a: Asking) {
        val bodies = listOf(
            "", "x", "[]", "{}", "{\"sha\":\"abc\",\"content\":\"aGVsbG8K\\nd29y\\nbGQ=\\n\",\"message\":\"API rate limit exceeded\"}", "{\"sha\":\" \",\"content\":\"\",\"message\":\" \"}", "{\"sha\":null,\"content\":null,\"message\":null}", "{\"sha\":7,\"content\":\"a\",\"message\":true}", "{\"sha\":[],\"content\":{},\"message\":[]}", "{\"content\":\"aGk\"}",
            "{\"content\":\"//79\"}", "{\"content\":\"aG-_\"}", "{\"message\":\"No \\\"such\\\" thing\"}", "{\"message\":\"RATE LIMIT\"}", "{\"content\":\"aGk=aGk=\"}",
        )
        val codes = listOf(401, 403, 404, 409, 422, 500, 200)
        val s = SiteState(repo = "someone/guide", branch = "main")
        for ((i, b) in (bodies + ParityStir.documents("GitHub answers", bodies)).withIndex()) a.ask("an answer read ${i + 1}", "answer", "body" to b, "codes" to codes) { listOf(SitePublish.shaIn(b), SitePublish.textIn(b), codes.map { SitePublish.failure(it, b, s) }) }
        for ((m, p, sha) in listOf(Triple("Publish", "<html>", null), Triple("Say \"it\" \u00e9", "", "abc"), Triple("x", "\u00e9\ud83c\udccf~", "abc"), Triple("", "ab", ""))) a.ask("what writes a page", "put", "message" to m, "page" to p, "sha" to sha) { SitePublish.putBody(m, p.encodeToByteArray(), "main", sha).toString() }
        val titles = listOf("The Fox deck", "", " ", "y".repeat(130), "x".repeat(119) + "\u00e9z")
        a.ask("the commit's words", "message", "of" to titles) { titles.map(SitePublish::message) }
    }

    private fun files(a: Asking) {
        val names = SitePublish.FILES
        val states = listOf(SiteState(), SiteState(pageHash = "p"), SiteState(pageHash = " ", assetsHash = " "), SiteState(assetsHash = "m"), SiteState(pageHash = "p", assetsHash = "m"), SiteState(written = mapOf("index.html" to "h1", "favicon.svg" to "h2")), SiteState(pageHash = "p", assetsHash = "m", written = mapOf("index.html" to "old")))
        val theres = listOf(emptyMap(), names.associateWith { "h1" }, mapOf("index.html" to "h1", "favicon.svg" to "h2", "mark-192.png" to "h3"), mapOf("index.html" to null, "CNAME" to "x"))
        for (s in states) for (t in theres) for (ours in listOf(emptyMap(), mapOf("index.html" to "h1", "mark-192.png" to "h3"))) {
            a.ask("what stands there that is not ours", "foreign", "names" to names, "there" to t.filterValues { it != null }, "state" to SitePublish.write(s), "ours" to ours) { SitePublish.foreign(names, t, s, ours).let { listOf(it, SitePublish.replacing(it)) } }
        }
        val b = SiteState(deck = "d", bookAt = 5)
        a.ask("whether the book has changed since", "behind", "states" to listOf(b, b.copy(deck = " ")).map(SitePublish::write), "times" to listOf(4, 5, 6)) { listOf(b, b.copy(deck = " ")).map { x -> listOf(4L, 5L, 6L).map { SitePublish.behind(x, it) } } }
        // Heavy Swarm's chapters stay home, by their exact ids, and a chapter whose id only begins so goes up.
        val chapter = { id: String -> "{\"title\":\"C $id\",\"id\":\"$id\",\"sections\":[]}" }
        val books = listOf("{\"title\":\"T\"}", "{\"title\":\"T\",\"chapters\":[${listOf("plan", "swarm-progress", "swarm-regional", "swarm-mine", "swarm", "").joinToString(",") { chapter(it) }}]}")
        for (t in books) a.ask("the book as it goes up", "book", "book" to t) { GuideBook.write(SitePublish.bookFor(GuideBook.read(t)!!)) }
        a.ask("no notes go up", "notes") { listOf(SitePublish.NOTES == BookNotes(), BookNotes.write(SitePublish.NOTES)) }
    }

    private fun state(a: Asking) {
        val whole = SitePublish.write(SiteState("a/b", "gh", "https://guide.test", "d", "T", 5, 4, "p", "m", mapOf("index.html" to "h", "a" to "b")))
        val states = listOf("", "{}", "x", whole, "{\"repo\":\"a/b\",\"branch\":\"main\",\"later\":1}", "{\"repo\":null}", "{\"written\":{\"a\":1}}", "{\"publishedAt\":\"7\"}")
        a.ask("no state at all", "state", "text" to null) { SitePublish.write(SitePublish.read(null)) }
        for (t in states + ParityStir.documents("site states", states)) a.ask("a state read and written", "state", "text" to t) { SitePublish.write(SitePublish.read(t)) }
    }
}
