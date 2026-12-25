package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.rules.Wikitext
import com.kaiharimoto.mastertool.core.ai.rules.YgoOrg
import com.kaiharimoto.mastertool.core.ai.rules.Yugipedia

/*
 * R6.4a, `ai-rules`: where Ai's rulings come from, read: a wiki page's text as words, its rulings and its sections; the
 * wiki's own answers; and Konami's OCG documentation, its name index, a card's FAQ and a Q&A, chosen and written for Ai.
 * Every page, card and ruling here is made up.
 */
internal object ParityAiRules {
    fun lane(): ParityLane {
        val a = Asking()
        wikitext(a)
        yugipedia(a)
        ygoOrg(a)
        return ParityLane("ai-rules", "com.kaiharimoto.mastertool.core.ai.rules: Wikitext, Yugipedia, YgoOrg", a.cases)
    }

    private val page = """
        <!-- kept by nobody -->{{Navigation|x=y}}
        '''Ember Fox''' is a [[Fire]] [[Monster Card|monster]].<ref>Not said here</ref>
        == TCG Rulings ==
        * This card can be [[Summon]]ed twice.<ref name="No.12950">[https://example.org/a Konami FAQ]: ''Ember Fox''</ref>
        ** Not on the same turn.
        *** Nor the next.
        words between
        ** A bullet of its own.<ref name="No.12950"/>
        *<ref name=other />
        * Cited by a name nobody wrote.<REF name = 'gone' />
        * Cited twice.<ref name="b">second</ref><ref>third</ref>
        == OCG Rulings ==
        * An OCG note.<ref name="b" />
        === Q&A Rulings ===
        {{Ruling
        | Q = Can {{card|Ember Fox}}
        be Summoned?
        | A = No, it [[Tide Herald#Text|cannot]].<br/>Not yet.
        | cite = 12950
        }}
        {{ruling | question = And now? | answer = Yes.| source = The rulebook | cite = 4}}
        {{Ruling|In order?|It is.|77}}
        {{Ruling|Only a question}}
        {{Ruling| A = Only an answer | cite = }}
        {{Ruling| Q = | A = }}
        {{Decklist|Fox}}
        {{Ruling| never closed
        === Previously Official Rulings ===
        * An old one.
        == References ==
        * Nothing here is a ruling.
        == See also ==
        * [[Tide Herald]]
    """.trimIndent()

    private fun shown(r: Wikitext.Ruling) = listOf(r.question, r.answer, r.cite, r.section, r.source, r.line())

    private fun wikitext(a: Asking) {
        val texts = listOf(
            "a page" to page, "nothing" to "", "links" to "[[Fox]] [[Fox|the fox]] [[File:Fox.png|thumb|A [[Fox]] here]] [[:Category:Foxes]] [[Category:Foxes]] [[Fox#Lore]] [[#Lore]] [[Fox (card)|]] [[a|b|c]] [[ image : x]] [[never",
            "links in links" to "[[Fox|[[Glass]] moth]] [[A]]]] ]] [[|b]] [[]]", "outside links" to "[https://example.org/x words here] [https://example.org/x] [//example.org y] [ftp://example.org z] [https://example.org/x a [b] c]",
            "marks" to "'''bold''' ''it'' '''''both''''' ''''''six'''''' it's a Fox's", "tags" to "a<br>b<BR />c<br/ >d <b>x</b> <span class=\"y\">z</span> 1 < 2 > 0 <3 </> <a<b> &lt;b&gt; &#9312; &amp;amp; __TOC__ __toc__ __NOEDITSECTION__",
            "comments" to "a<!-- b\n c -->d<!-- e", "a comment to a last line end" to "a<!-- b\n", "references" to "a<ref name=\"x\" />b<ref>c</ref>d<REF name=y>e\nf</Ref >g<references />h<references group=\"n\">i</references>j<ref>k <refs>l</refs>",
            "headings" to "= One =\n== Two ==\n===Three===\n======= Seven =======\n== Uneven =\n= Uneven ==\n== ==\n====\n==\n= = =\n==a== b\n  == Indented ==  \nText == not ==",
            "lists" to "* a\n** b\n*** c\n# one\n# two\n## in\n## in two\n# three\n* x\n# again\n:indented\n:: twice\n; term\n#* mixed\n#: more\n\n# after a gap\nwords\n# after words\n********* nine\n######### nine\n######### ten\n*", "tables" to "{| class=x\n|+ Caption || more\n|-\n! Head !! Two\n|-\n| a || b\n|c\n|| odd\n|}\n|",
            "spaces" to "  a \t  b\u00a0\u00a0c \u00a0 d\u2003\u2003e  \n\n\n\n f\r\n\u0085 \n g", "templates" to "{{card|Ember  Fox}} {{C|x|y}} {{Arch}} {{Ruby|a|b}} {{Series_|x}} {{no_wrap|x}} {{Nowrap|1=x}} {{nowrap|1=x|y}} {{Unknown|x}} {{card|{{c|deep}} [[a|b]]}} {{card|[[a|b]}} {{}} }} {{card|x}",
            "a decklist" to "{{Decklist|My [[Fox]] list|monsters = * 3 Ember Fox\n* 2 {{card|Glass Moth}}\n|spells=One Gate|empty = |2nd part = x|a.b = c| = d|\u00df = sharp|traps=1. a}}", "a combo named with an underscore" to "{{Combo_steps|Summon|end = Tide Herald}}", "counts within counts" to "# one\n## in\n## in two\n# two\n## in\n### deep\n## in two\n### deep", "a combo" to "Before {{Combo steps|\n# Summon\n# Draw\n|end = Tide Herald}} after",
            "a ruling in the text" to "{{Ruling|Q=Can it?|A=No.}} {{Ruling|A=Only so.}} {{ruling|in order|not read here}}", "a template that is no card's" to "{{card|a{{b}}", "wide" to "\ud83c\udccf '''\ud83c\udccf''' [[\ud83c\udccf|\u00e9\ud83c\udccf]] {{card|\ud83c\udccf}}\n== \ud83c\udccf ==",
        )
        val marks = listOf("[[", "]]", "{{", "}}", "|", "''", "'''", "<ref>", "</ref>", "<ref name=\"x\" />", "<ref name=\"x\">", "<br>", "<!--", "-->", "\n* ", "\n** ", "\n# ", "\n## ", "\n== A ==\n", "\n=== B ===\n", "==", "{{Ruling|", "{{card|", "\n| Q = ", "| A = ", "| cite = ", "[https://example.org/x ", "]", "\n", "{|", "|}", "{{Decklist|", "{{Combo steps|", "&amp;", "&lt;", "__TOC__", "=", "{{Ruby|a|b}}", ":", ";", "No.12", "<", ">")
        for ((what, t) in texts + ParityStir.texts("wikitext", texts.map { it.second }, marks).mapIndexed { i, t -> "shaken ${i + 1}" to t }) {
            a.ask("as words: $what", "plain", "text" to t) { Wikitext.plain(t) }
            a.ask("in sections: $what", "sections", "text" to t) { Wikitext.sections(t).map { listOf(it.level, it.title, it.body) } }
        }
        val rulings = listOf(
            "a page" to page, "one bullet and no heading" to "* Alone.", "a nested one first" to "** Under nothing.\n** And again.", "levels" to "== A ==\n==== B ====\n=== C ===\n* c\n== D ==\n* d\n= E =\n* e",
            "headings that hold none" to "== SOURCES ==\n* a\n== External links ==\n* b\n== Navigation ==\n* c\n== Sources of truth ==\n* d", "a heading over two lines" to "== {{card|a\nb}} ==\n* x", "a line that begins with a template" to "== A ==\n* a\n{{card|x}}\n** b\n  {{Ruling|q|r}} trailing\n{{Ruling|x",
            "numbers and names" to "* a<ref>12</ref>\n* b<ref>\u0661\u0662</ref>\n* c<ref>Q12</ref>\n* d<ref>'''7'''</ref>\n* e<ref></ref>\n* f<ref name=\"n\"> </ref>\n* g<ref name=\"n\"/>\n* h<ref name=\"n\">late</ref>", "empty bullets between" to "* a\n*\n** b\n\n** c\ntext\n** d",
        )
        for ((what, t) in rulings + ParityStir.texts("rulings", rulings.map { it.second }, marks).mapIndexed { i, t -> "shaken ${i + 1}" to t }) a.ask("its rulings: $what", "rulings", "text" to t) { Wikitext.rulings(t).map(::shown) }
    }

    private fun yugipedia(a: Asking) {
        val names = listOf("Ember Fox", " Fox & Moth #2? ", "\u00c9tude 100%+a=b", "A/B: C", "a_b", "")
        a.ask("the wiki's addresses", "wiki", "of" to names, "section" to 3, "limit" to 5) {
            names.map { listOf(Yugipedia.rulingsUrl(it), Yugipedia.parseUrl(it), Yugipedia.parseUrl(it, 3), Yugipedia.sectionsUrl(it), Yugipedia.searchUrl(it), Yugipedia.searchUrl(it, 5)) }
        }
        val answers = listOf(
            """{"parse":{"title":"Fox","wikitext":"''Fox''"}}""", """{"parse":{"wikitext":{"*":"older shape"}}}""", """{"parse":{"wikitext":{"x":"y"}}}""", """{"parse":{"wikitext":null}}""", """{"parse":{"wikitext":12}}""", """{"parse":{"wikitext":["a"]}}""", """{"parse":[]}""", """{}""",
            """{"error":{"code":"missingtitle"}}""", """{"error":null,"parse":{"wikitext":"x","sections":[]}}""", "[]", "not JSON", "", "{parse:{wikitext:x}}", """{"parse":{"sections":[]}}""", """{"parse":{"sections":{}}}""",
        )
        a.ask("what the wiki answered", "answers", "of" to answers) { answers.map { listOf(Yugipedia.isError(it), Yugipedia.wikitextOf(it), Yugipedia.hasSections(it)) } }
        val sections = """{"parse":{"sections":[{"index":"1","line":"Playing <i>style</i>"},{"index":"T-1","line":"Playing style, elsewhere"},{"index":2,"line":"Decklists &amp; more"},{"index":"3"},{"line":"No index"},{"index":"4","line":null},7,{"index":" 5","line":"x"},{"index":"6","line":" PLAYING CARDS<> "}]}}"""
        for (wanted in listOf(emptyList(), listOf("playing"), listOf(" & ", "nothing"), listOf("i>"), listOf(""))) a.ask("sections named ${wanted.joinToString()}", "sectionIndex", "text" to sections, "wanted" to wanted) { Yugipedia.sectionIndex(sections, wanted) }
        for (t in listOf("{}", """{"error":1,"parse":{"sections":[{"index":"1","line":"a"}]}}""", "x")) a.ask("sections of $t", "sectionIndex", "text" to t, "wanted" to emptyList<String>()) { Yugipedia.sectionIndex(t, emptyList()) }
        val hits = listOf("""{"query":{"search":[{"title":"Fox & Moth","snippet":"an <span class=\"m\">Ember</span> Fox &quot;x&quot; <> y"},{"title":5},{"snippet":"no title"},{"title":null},3,{"title":"B","snippet":null}]}}""", """{"query":{"search":{}}}""", """{"query":[]}""", "", "{}")
        a.ask("what the wiki's search found", "hits", "of" to hits) { hits.map { t -> Yugipedia.searchHits(t).map { listOf(it.title, it.url, it.snippet) } } }
    }

    private val names = mapOf(900000001 to "Ember Fox", 12 to "Glass Moth", 5 to "Tide Herald")

    private fun ygoOrg(a: Asking) {
        a.ask("its addresses and fixed words", "org", "id" to 900000001) {
            listOf(
                YgoOrg.BASE, YgoOrg.NOT_TCG, YgoOrg.INDEX_URL, digested(YgoOrg.ATTRIBUTION), digested(YgoOrg.CAVEAT), YgoOrg.MAX_QAS, YgoOrg.cardUrl(900000001), YgoOrg.qaUrl(900000001), YgoOrg.cardPage(900000001), YgoOrg.qaPage(900000001), Yugipedia.ATTRIBUTION, Yugipedia.API,
                YgoOrg.Status.entries.map { listOf(it.word, it.meaning, it.shown) }, listOf("confirmed", "unconfirmable", "outdated", "zombie", "untranslated", "Confirmed", "", null).map { YgoOrg.Status.of(it).word },
            )
        }
        val index = """{"Ember Fox":[900000001],"\"Ember Fox\"":[900000001,900000002],"EMBER  fox":[9],"Glass\u00a0Moth":[12],"Glass Moth of Old":[12],"Tide-Herald!":[5,5],"None":[],"Words":["x",7,"8",1.5,null],"Not a list":3,"\u00c9tude":[20],"!!":[21],"tide herald":[22],"Snake":[30],"\"":[31]}"""
        val asked = listOf("Ember Fox", " ember   FOX ", "\"ember fox\"", "\"Ember Fox\"", "emberfox", "Glass Moth", "glass\u00a0moth", "Tide Herald", "TIDE HERALD!", "tide-herald", "Words", "None", "\u00e9tude", "!!", "??", "", "\"", "\"\"", "Snakes")
        val ids = listOf(900000001, 12, 5, 7, 8, 1, 31)
        a.ask("the name index", "index", "text" to index, "names" to asked, "ids" to ids, "known" to listOf("Glass Moth of Old", "\"Ember Fox\"")) {
            val i = YgoOrg.index(index).getOrThrow()
            listOf(i.size, asked.map { i.id(it) }, ids.map { i.names(it) }, ids.map { i.name(it) }, ids.map { i.name(it) { n -> n == "Glass Moth of Old" || n == "\"Ember Fox\"" } })
        }
        val none = listOf("{}", "[]", "x", """{"a":[]}""", """{"a":"b"}""")
        a.ask("no name index", "indexes", "of" to none) { none.map { YgoOrg.index(it).exceptionOrNull()?.message } }
        cards(a)
        val picks = listOf(Triple(listOf(3, 9, 3, 1, 12), null, 8), Triple(listOf(3, 9, 3, 1, 12), listOf(3, 12, 40), 8), Triple((1..12).toList(), null, 8), Triple(listOf(3, 9), emptyList(), 8), Triple(listOf(3, 9), null, 1), Triple(listOf(3, 9), null, -1))
        a.ask("which Q&As to read", "pick", "of" to picks.map { listOf(it.first, it.second, it.third) }) { picks.map { (q, w, m) -> YgoOrg.pick(q, w, m) } }
        val said = listOf("<<900000001>> and <<12>>", "<<99>> <<99999999999>> <<0012>>", "<< 12>> <<a>> <<12> >>", "<<<12>>>", "\ud83c\udccf<<5>>\ud83c\udccf", "")
        a.ask("card references named", "names", "of" to said, "names" to names) { said.map { YgoOrg.names(it) { id -> names[id] } } }
        val dates = listOf(null, "2017-03-24", "2022-12-30", "2024-01-02", "")
        a.ask("what a date says", "dates", "of" to dates) { dates.map { YgoOrg.dateWords(it) } }
    }

    private fun cards(a: Asking) {
        val faq = """{"cardId":900000001,"cardData":{"en":{"name":"Ember Fox"},"ja":{"name":"\u72d0"}},"qaIndex":[3,"4",null,"x",1.5,12],"faqData":{
            "meta":{"ja":{"date":"2024-05-01"},"en":{"date":"2024-05-02"}},
            "entries":{"0":[{"ja":"\u5168\u4f53","en":"On <<12>> as a whole."},{"en":"An older note."},{"ja":"\u672a\u8a33"},{"ja":"x","en":"Warned.","note":{"type":"invalid_tcg","body":"In the TCG <<5>> may."}},{"ja":"x","en":"Warned of nothing.","note":{"type":"invalid_tcg"}},{"ja":"x","en":"Another note.","note":{"type":"other","body":"b"}}],
            "10":[{"ja":"\u3010\u2469\u306b\u3064\u3044\u3066\u3011","en":"About \u2469"},{"ja":"y","en":"Ten."}],"2":[{"ja":"\u3010\u300ea\u300f\u3011 \u306b","en":null},{"ja":"y","en":"Two."}],"1":[{"ja":"z","en":"One, no heading."}],"11":[{"ja":"z","en":"Eleven."}],"20":[{"ja":"z","en":"Twenty."}],"21":[{"ja":"z","en":"Twenty-one."}],"3":[{"ja":"\u3010only a heading\u3011"}],"4":[],"5":{},"6":[3],"a":[{"ja":"z"}],"07":[{"ja":"z"}],"-1":[{"ja":"\u3010m\u3011","en":"Minus one."}],"-2":[{"ja":"z","en":"Minus two."}]},
            "pendEntries":{"0":[{"ja":"p","en":"Pendulum."}],"1":[{"ja":"q","en":"Its first part."},{"en":"gone"}]}}}"""
        val answers = listOf(
            "whole" to faq, "Japanese alone" to """{"cardId":"12","cardData":{"ja":{"name":"\u86fe"}},"faqData":{"entries":{"0":[]}}}""", "no FAQ" to """{"cardId":5,"cardData":{"en":{"name":7}}}""", "nothing known" to """{"cardId":77}""", "no id" to """{"cardData":{}}""", "an id that is none" to """{"cardId":"x"}""", "a list" to "[]", "torn" to "{",
        )
        for ((what, t) in answers + ParityStir.documents("faqs", answers.map { it.second }).mapIndexed { i, t -> "shaken ${i + 1}" to t }) a.ask("a card's FAQ: $what", "card", "text" to t) {
            YgoOrg.card(t).fold({ c -> listOf(c.id, c.name, c.sections.map { s -> listOf(s.label, s.notes.map { listOf(it.text, it.translated, it.tcg) }) }, c.faqDate, c.translatedDate, c.outdatedNotes, c.qaIds) }, { it.message })
        }
        fun qa(id: Int, en: String? = null, ja: String? = null, extra: String = "") = """{"qaData":{${listOfNotNull(en?.let { "\"en\":{\"id\":$id,$it}" }, ja?.let { "\"ja\":{\"id\":$id,$it}" }).joinToString(",")}}$extra}"""
        val ja = """"question":"\u8cea <<12>>","answer":"\u7b54","thisSrc":{"date":"2024-02-03"}"""
        val qas = listOf(
            "confirmed" to qa(3, """"question":" Can <<900000001>>? ","answer":"Yes, <<99>>.\n","translationStatus":"confirmed","tlSrc":{"date":"2020-01-01"}""", ja, ""","cards":[900000001,"12",null],"notes":{"invalid_tcg":[{"body":"Not in the TCG with <<5>>."},{"x":1},3],"precedent":[{"body":"<<12>> too"}]}"""),
            "outdated" to qa(12, """"question":"Old?","answer":"Old.","translationStatus":"outdated"""", ja), "retracted" to qa(9, """"question":"Gone?","answer":"Gone.","translationStatus":"zombie"""", ja), "retracted, with nothing" to qa(8, """"translationStatus":"zombie""""),
            "untranslated" to qa(4, null, ja), "no answer in English" to qa(5, """"question":"Half?","translationStatus":"confirmed"""", ja), "a title for a question" to qa(6, """"title":"The title","answer":"A.","translationStatus":"unconfirmable","tlSrc":{"date":"2017-03-24"},"thisSrc":{"date":"2019-01-01"}"""),
            "its own date alone" to qa(7, """"question":"Q","answer":"A","thisSrc":{"date":"2022-12-30"}"""), "no question" to qa(1, """"answer":"A","translationStatus":"confirmed""""), "no answer at all" to qa(1, null, """"question":"Q""""), "no id" to """{"qaData":{"en":{"question":"Q","answer":"A"}}}""", "an id in Japanese alone" to """{"qaData":{"en":{"question":"Q","answer":"A"},"ja":{"id":44}}}""",
            "nothing" to """{"qaData":{}}""", "no Q&A" to "{}", "a list" to "[1]", "no date" to qa(2, """"question":"Q","answer":"A","translationStatus":"confirmed""""), "an empty date" to qa(20, """"question":"Q","answer":"A","translationStatus":"confirmed","tlSrc":{"date":""}"""),
        )
        for ((what, t) in qas + ParityStir.documents("qas", qas.map { it.second }).mapIndexed { i, t -> "shaken ${i + 1}" to t }) a.ask("a Q&A: $what", "qa", "text" to t) {
            YgoOrg.qa(t).fold({ q -> listOf(q.id, q.cards, q.question, q.answer, q.date, q.status.word, q.translated, q.tcg, q.precedent) }, { it.message })
        }
        val read = qas.mapNotNull { (_, t) -> t.takeIf { YgoOrg.qa(t).isSuccess } }
        val written = listOf(
            listOf(0, read, read.size, null), listOf(0, read.take(3), 40, "Glass Moth"), listOf(1, emptyList<String>(), 0, null), listOf(1, emptyList<String>(), 0, "Ember Fox"), listOf(2, read.takeLast(1), 1, null), listOf(3, emptyList<String>(), 2, null),
        )
        for ((n, w) in written.withIndex()) a.ask("written for Ai ${n + 1}", "org-text", "card" to answers[w[0] as Int].second, "qas" to w[1], "total" to w[2], "with" to w[3], "names" to names) {
            @Suppress("UNCHECKED_CAST")
            YgoOrg.text(YgoOrg.card(answers[w[0] as Int].second).getOrThrow(), (w[1] as List<String>).map { YgoOrg.qa(it).getOrThrow() }, w[2] as Int, { id -> names[id] }, w[3] as String?)
        }
    }
}
