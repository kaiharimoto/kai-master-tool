package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.crew.Schedule
import com.kaiharimoto.mastertool.core.ai.crew.Schedules
import com.kaiharimoto.mastertool.core.data.StoredDeck
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.DeckEntry
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.prefs.UiPreferences
import com.kaiharimoto.mastertool.core.sync.ConflictRule
import com.kaiharimoto.mastertool.core.sync.GuideHistory
import com.kaiharimoto.mastertool.core.sync.GuideMerge
import com.kaiharimoto.mastertool.core.sync.InboundPath
import com.kaiharimoto.mastertool.core.sync.JsonMerge
import com.kaiharimoto.mastertool.core.sync.LocalItem
import com.kaiharimoto.mastertool.core.sync.Manifest
import com.kaiharimoto.mastertool.core.sync.ManifestCache
import com.kaiharimoto.mastertool.core.sync.Sync
import com.kaiharimoto.mastertool.core.sync.SyncException
import com.kaiharimoto.mastertool.core.sync.SyncMerges
import com.kaiharimoto.mastertool.core.sync.SyncPlan
import com.kaiharimoto.mastertool.core.sync.SyncPrefs
import com.kaiharimoto.mastertool.core.sync.SyncState
import com.kaiharimoto.mastertool.core.sync.SyncedDeck
import com.kaiharimoto.mastertool.core.sync.SyncedPrefs
import com.kaiharimoto.mastertool.core.sync.Taken
import com.kaiharimoto.mastertool.core.sync.SyncTaken
import com.kaiharimoto.mastertool.core.sync.Was
import com.kaiharimoto.mastertool.core.sync.Version
import kotlinx.serialization.KSerializer
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject

/*
 * R7.10a, what sync decides: which rule a file merges by, what is done with each item, how two edits of one file become one,
 * and what of the settings and of a deck travels. The engine that puts them together is `ParitySyncEngine.kt`.
 */
internal object ParitySync {
    fun lanes(): List<ParityLane> = listOf(plan(), merges(), files(), guides(), items())

    private fun lane(name: String, kotlin: String, asked: (Asking) -> Unit) = ParityLane(name, "com.kaiharimoto.mastertool.core.sync: $kotlin", Asking().also(asked).cases)

    private fun text(v: Version?): String? = v?.let { Sync.json.encodeToString(Version.serializer(), it) }
    private fun text(m: Manifest): String = Sync.json.encodeToString(Manifest.serializer(), m)
    private fun texts(of: Map<String, Version>): Map<String, String?> = of.mapValues { text(it.value) }

    /** What [block] answers, or what a sync's failure says; anything else thrown is only that. */
    fun outcome(block: () -> Any?): Any? = try {
        mapOf("ok" to block())
    } catch (e: SyncException) {
        mapOf("said" to e.message)
    } catch (e: Exception) {
        mapOf("fault" to true)
    }

    // ---- sync-plan -----------------------------------------------------------------------------------------------------

    private const val BOOK = "ai/guides/deck-1.book.json"
    private const val PLAIN = "ai/world/a.json"

    private fun plan() = lane("sync-plan", "Sync.rule and latest, Version, Manifest, SyncState, SyncPlan, GuideHistory, ManifestCache, InboundPath.guideDeck") { a ->
        val paths = listOf(
            "decks/a.json", "decks", "prefs/neue.json", "prefs/", "webs/w.json", "ai/MEMORY.md", "ai/SOUL.md", "ai/USER.md", "ai/skills/x.md", "ai/skills/x/SKILL.md", "ai/decks/d.md", "ai/x.markdown", "MEMORY.md",
            "ai/reports/d.json", "ai/reports/d.txt", "ai/predictions.json", "ai/predictions.json/x", "ai/playbooks/d.json", "ai/playbooks/d.txt", "ai/evidence/d.json", "ai/schedules.json", "ai/schedules.jsonl", "ai/feedback.jsonl",
            BOOK, "ai/guides/deck-1.notes.json", "ai/guides/deck-1.suggestions.json", "ai/guides/a b.book.json", "ai/guides/a b.notes.json", "ai/guides/a b.suggestions.json", "ai/guides/x/deck-1.book.json", "ai/guides/x/d.suggestions.json",
            "ai/guides/.book.json", "ai/guides/deck-1.book.json.tmp", "ai/guides/deck-1.v2.book.json", "ai/guides/deck-1", "ai/guides/deck-1.md", "guides/deck-1.book.json", "ai/guides/\u00e9t\u00e9.book.json", "ai/guides/${"x".repeat(81)}.book.json", "ai/guides/${"x".repeat(80)}.book.json",
            "ai/mail/p/1.json", "ai/brain/d/items.json", "ai/brain/d/archive.json", "ai/brain/items.json", "ai/brain/d/sleeps/1.json", "ai/mail/items.json", "ai/guide-recovery/deck-1.book.json/ab.json", "world/x.json", "art/1/a.png", "", "shootout/d/alone.json", "shootout/d/o.json", "shootout/d/versus/alone.1.2.json", "shootout/d/o.priors.json", "shootout/d/o.ablation.json", "shootout/d/o.rubric.md", "shootoutx/d/o.json", "x/shootout/d/o.json", "shootout",
            "decksx/a.json", "prefsx.json", "aix.md", "ai/skillsx.md", "ai/reportsx.json", "ai/playbooksx.json", "ai/evidencex.json", "ai/guidesx.suggestions.json", "ai/brainx/items.json", "ai/brainx/archive.json",
        )
        a.ask("which rule a file merges by", "rule", "of" to paths) { paths.map { Sync.rule(it).name } }
        a.ask("which deck's guide a file is", "deck", "of" to paths) { paths.map(InboundPath::guideDeck) }
        orders(a)
        versions(a)
        plans(a)
        histories(a)
        documents(a)
        caches(a)
        taken(a)
    }

    /** The order a Java table lists its keys in, for one begun empty and one begun from another. */
    private fun orders(a: Asking) {
        fun ask(name: String, first: List<String>, then: List<String>, gone: List<String> = emptyList()) = a.ask(name, "order", "first" to first, "then" to then, "gone" to gone) {
            val m = if (first.isEmpty()) HashMap<String, Int>() else HashMap(first.associateWith { 0 })
            gone.forEach { m.remove(it) }
            then.forEach { m[it] = 1 }
            m.keys.toList()
        }
        fun many(n: Int, of: String = "decks/deck-") = (1..n).map { "$of$it.json" }
        for (n in listOf(1, 2, 3, 4, 6, 7, 11, 12, 13, 24, 25, 48, 49, 100, 200)) {
            ask("$n keys put in an empty table", emptyList(), many(n))
            ask("a table made from one of $n", many(n), emptyList())
            ask("a table made from one of $n, and three more", many(n), many(3, "webs/"))
        }
        ask("keys that share a bucket", emptyList(), listOf("Aa", "BB", "AaAa", "BBBB", "AaBB", "BBAa", "x"))
        ask("keys that share a bucket, the other way", listOf("BBAa", "AaBB", "BBBB", "AaAa", "BB", "Aa"), listOf("Aa", "x"))
        ask("a key taken out and put back", many(20), listOf("decks/deck-3.json"), listOf("decks/deck-3.json", "decks/deck-9.json"))
        ask("a table that shrank keeps its size", emptyList<String>(), many(5))
        ask("most taken out", many(30), listOf("Aa", "BB"), many(28))
        ask("past the table's end", listOf("\u00e9", "\ud83c\udccf", ""), listOf("Z", "z"))
    }

    private fun versions(a: Asking) {
        val of = listOf(Version("x", 10, "a"), Version("x", 10, "b"), Version("y", 11, "a"), Version("", 10, "b", true), Version("x", 12, "a", true), Version("", 5, "a"), Version("x", -4, ""), Version("x", 10, "\ud83c\udccf"), Version("x", 10, "\uff5e"))
        a.ask("which of two is the newer, and what each holds", "newer", "of" to of.map(::text)) { mapOf("newer" to of.map { x -> of.map { y -> x.newerThan(y) } }, "content" to of.map { it.content }) }
        val manifests = listOf(
            Manifest("a", "Desk", 3, mapOf("p" to of[0], "q" to of[3], "r" to of[4])), Manifest("b", items = mapOf("p" to of[1], "q" to of[0], "s" to of[5])), Manifest("c", " ", items = mapOf("p" to of[1].copy(hash = "z"), "r" to of[2])),
        )
        for ((i, order) in listOf(manifests, manifests.reversed(), manifests.take(1), emptyList()).withIndex()) {
            a.ask("the newest of every item ${i + 1}", "latest", "of" to order.map(::text)) { texts(Sync.latest(order).toSortedMap()) }
        }
    }

    private fun metas(l: SyncPlan.LocalMeta?) = l?.let { listOf(it.hash, it.at) }

    private fun step(s: SyncPlan.Step): Any = when (s) {
        is SyncPlan.Step.Send -> listOf("send", s.path, s.hash, s.at)
        is SyncPlan.Step.Tombstone -> listOf("tombstone", s.path)
        is SyncPlan.Step.Take -> listOf("take", s.path, text(s.version), s.republish)
        is SyncPlan.Step.Agree -> listOf("agree", s.path, text(s.version))
        is SyncPlan.Step.Conflict -> listOf("conflict", s.path, metas(s.local), text(s.remote), text(s.base), s.localWins, s.apart)
    }

    private fun askPlan(a: Asking, name: String, base: Map<String, Version>, local: Map<String, SyncPlan.LocalMeta>, remote: Map<String, Version>, me: String = "a") =
        a.ask(name, "plan", "base" to texts(base), "local" to local.mapValues { metas(it.value) }, "remote" to texts(remote), "me" to me) { SyncPlan.plan(base, local, remote, me).map(::step) }

    private fun plans(a: Asking) {
        val seen = { m: Map<String, Long>, bases: List<String> -> GuideHistory(m, bases) }
        val bases = mapOf(
            "nothing agreed" to null, "x agreed" to Version("x", 10, "a"), "x agreed as b's" to Version("x", 10, "b"), "gone agreed" to Version("", 10, "a", true), "an empty hash agreed" to Version("", 10, "a"),
            "an edit of a guide" to Version("x", 10, "a", guide = seen(mapOf("a" to 4L), listOf("w", "v"))), "an edit that holds b's" to Version("x", 10, "a", guide = seen(mapOf("b" to 40L), listOf("w"))),
            "a guide taken out" to Version("", 10, "a", true, seen(mapOf("a" to 4L), listOf("w"))),
        )
        val locals = listOf(null, SyncPlan.LocalMeta("x", 10), SyncPlan.LocalMeta("y", 12), SyncPlan.LocalMeta("z", 9), SyncPlan.LocalMeta("z", 20), SyncPlan.LocalMeta("z", 99))
        val remotes = listOf(
            null, Version("x", 10, "a"), Version("x", 20, "b"), Version("y", 20, "b"), Version("y", 10, "b"), Version("y", 5, "b"), Version("", 20, "b", true), Version("y", 20, "b", guide = seen(mapOf("a" to 9L), listOf("u", "v", "w"))),
            Version("y", 10, "b", guide = seen(emptyMap(), emptyList())), Version("y", 20, "b", guide = seen(mapOf("a" to 10L), listOf("w"))), Version("", 20, "b", true, seen(mapOf("a" to 3L), listOf("w"))), Version("x", 20, "b", guide = seen(emptyMap(), listOf("w"))),
        )
        for ((name, b) in bases) for (path in listOf(PLAIN, BOOK)) {
            val base = LinkedHashMap<String, Version>()
            val local = LinkedHashMap<String, SyncPlan.LocalMeta>()
            val remote = LinkedHashMap<String, Version>()
            // Every pair side by side, each at a path of its own: a guide's names a deck of its own.
            for ((i, l) in locals.withIndex()) for ((j, r) in remotes.withIndex()) {
                val p = path.replace("deck-1", "d$i-$j").replace("a.json", "$i-$j.json")
                b?.let { base[p] = it }; l?.let { local[p] = it }; r?.let { remote[p] = it }
            }
            askPlan(a, "$name, at ${if (path == BOOK) "a guide" else "a file"}", base, local, remote)
        }
        // Each device published its own, and the guide here stands as it was published: the versions' times judge, not the file's.
        for ((name, here, theirs) in listOf(Triple("later", 5L, 40L), Triple("earlier", 90L, 60L), Triple("at one time", 90L, 50L), Triple("at one time, on a device named after", 5L, 50L)))
            askPlan(a, "a guide as it was published here, theirs published ${if (theirs > 50) "after" else "before"}: $name", mapOf(BOOK to Version("x", 50, if (name.endsWith("after")) "c" else "a", guide = seen(mapOf("a" to 4L), listOf("w")))), mapOf(BOOK to SyncPlan.LocalMeta("x", here)), mapOf(BOOK to Version("y", theirs, "b", guide = seen(mapOf("b" to 4L), listOf("w")))))
        val names = listOf("b", "B", "a/b", "a", "\u00e9", "\ud83c\udccf", "\uff5e", "a.b")
        askPlan(a, "steps in the order of their names", names.take(3).associateWith { Version("x", 1, "a") }, names.drop(2).associateWith { SyncPlan.LocalMeta("y", 2) }, names.take(6).associateWith { Version("y", 3, "b") })
        for ((i, drawn) in ParityStir.made("plan") { _, r -> listOf(world(r)) }.withIndex()) askPlan(a, "drawn $i", drawn.first, drawn.second, drawn.third)
        // What is no guide, each device having published its own (B900): whose the one agreed is, and what is here now.
        val item = "webs/1.json"
        for ((name, by) in listOf("made here" to "a", "taken from another" to "c")) for ((what, l) in listOf("as it was agreed" to "x", "changed since" to "z", "deleted since" to null)) {
            val here = l?.let { mapOf(item to SyncPlan.LocalMeta(it, 60)) }.orEmpty()
            val ours = Version("x", 50, by, guide = seen(mapOf("a" to 4L), listOf("w", "v")))
            val theirs = Version("y", 55, "b", guide = seen(mapOf("b" to 4L), listOf("v")))
            for ((of, r) in listOf(
                "theirs unseen" to theirs, "theirs unseen and earlier" to theirs.copy(at = 45), "theirs a deletion" to theirs.copy(hash = "", deleted = true), "theirs made of the same content" to theirs.copy(guide = seen(mapOf("b" to 4L), listOf("x"))),
                "theirs what this was made of" to theirs.copy(hash = "w"), "theirs made with this in it" to theirs.copy(guide = seen(mapOf(by to 50L), listOf("x"))), "theirs with no history" to theirs.copy(guide = null),
                "theirs made over one with none, before" to theirs.copy(guide = seen(mapOf("" to 49L), emptyList())), "theirs made over one with none, after" to theirs.copy(guide = seen(mapOf("" to 50L), emptyList())), "nothing in common" to theirs.copy(guide = seen(emptyMap(), emptyList())),
            )) askPlan(a, "one $name, $what, $of", mapOf(item to ours), here, mapOf(item to r))
            askPlan(a, "a deletion $name, $what, theirs unseen", mapOf(item to ours.copy(hash = "", deleted = true)), here, mapOf(item to theirs))
        }
    }

    /** What syncs that ended early wrote down, laid over what was agreed, and what of it stands with what is here (B907, B1285). */
    private fun taken(a: Asking) {
        val path = "decks/a.json"
        fun v(hash: String, at: Long) = Version(hash, at, "b", hash.isEmpty())
        fun ask(name: String, state: SyncState, lines: List<Taken>, here: Map<String, Was>) = a.ask(
            name, "taken", "state" to Sync.json.encodeToString(SyncState.serializer(), state), "lines" to lines.map { Sync.json.encodeToString(Taken.serializer(), it) },
            "here" to here.mapValues { listOf(it.value.hash, it.value.at) },
        ) {
            val over = SyncTaken.over(state, lines)
            mapOf(
                "state" to texts(over.state.items.toSortedMap()),
                "stands" to texts(SyncTaken.stands(over.state.items, over.undone, here.mapValues { LocalItem(it.value.hash, it.value.at) { ByteArray(0) } }).toSortedMap()),
            )
        }
        val state = SyncState("a", mapOf(path to v("h1", 20), "webs/1.json" to v("w", 5)), lastSync = 7)
        fun line(version: Version, was: Was? = null, over: Long = 7) = Taken("m", mapOf(path to version), over, was?.let { mapOf(path to it) }.orEmpty())
        val here = Was("h1", 3)
        for ((name, lines) in listOf(
            "nothing" to emptyList(),
            "a deletion" to listOf(line(v("", 30), here)),
            "a deletion of an app of before" to listOf(line(v("", 30))),
            "a deletion said twice" to listOf(line(v("", 30), here), line(v("", 31), here)),
            "a deletion of what came before it" to listOf(line(v("h2", 40)), line(v("", 30), Was("h2", 8))),
            "an older deletion said twice of what came before it" to listOf(line(v("h2", 40)), line(v("", 30), Was("h2", 8)), line(v("", 30), Was("h2", 8))),
            "a deletion of one put back" to listOf(line(v("", 30), here), line(v("", 50), Was("h1", 9))),
            "one that came after the deletion" to listOf(line(v("", 30), here), line(v("h2", 40))),
            "an older deletion of another state" to listOf(line(v("", 10), here, over = 6)),
            "a newer deletion of another state" to listOf(line(v("", 30), here, over = 6)),
            "a deletion of what was never agreed" to listOf(Taken("m", mapOf("ai/new.md" to v("", 30)), 7, mapOf("ai/new.md" to Was("n", 1)))),
        )) for ((what, held) in listOf("as it was" to here, "as what came" to Was("h2", 8), "put back" to Was("h1", 9), "another" to Was("h3", 3), "gone" to null)) {
            ask("$name, and it is here $what", state, lines, held?.let { mapOf(path to it, "ai/new.md" to Was("n", 1)) }.orEmpty())
        }
    }

    private fun history(r: SplitMix) = GuideHistory(listOf("a", "b", "c").filter { r.below(2) == 0 }.associateWith { r.below(30).toLong() } + (if (r.below(4) == 0) mapOf("" to r.below(30).toLong()) else emptyMap()), List(r.below(4)) { "h${r.below(5)}" })
    private fun version(r: SplitMix, guide: Boolean): Version = r.below(5).let { k -> Version(if (k == 0) "" else "h${r.below(5)}", r.below(30).toLong(), listOf("a", "b", "c")[r.below(3)], k == 0, if (guide && r.below(5) > 0) history(r) else null) }

    private fun world(r: SplitMix): Triple<Map<String, Version>, Map<String, SyncPlan.LocalMeta>, Map<String, Version>> {
        val paths = (1..12).map { if (it % 3 > 0) "ai/guides/d$it.book.json" else "webs/$it.json" }
        fun <T> some(make: (Boolean) -> T): Map<String, T> = paths.filter { r.below(5) > 0 }.associateWith { make(it.startsWith("ai/")) }
        return Triple(some { version(r, it || r.below(3) > 0) }, some { SyncPlan.LocalMeta("h${r.below(5)}", r.below(30).toLong()) }, some { version(r, it || r.below(3) > 0) })
    }

    private fun histories(a: Asking) {
        val g = { m: Map<String, Long>, bases: List<String> -> GuideHistory(m, bases) }
        val one = Version("x", 10, "a", guide = g(mapOf("a" to 4L, "b" to 7L), listOf("w", "v")))
        val two = Version("y", 12, "b", guide = g(mapOf("c" to 2L, "a" to 9L), listOf("v", "u")))
        val gone = Version("", 13, "c", true, g(emptyMap(), listOf("t")))
        val many = Version("z", 1, "d", guide = g(emptyMap(), (1..20).map { "b$it" }))
        fun after(name: String, vararg of: Version?) = a.ask("an edit made over $name", "after", "of" to of.map(::text)) { text(Version(guide = GuideHistory.after(*of))) }
        after("nothing", null, null); after("one", one); after("two", one, two); after("two, the other way", two, one); after("the same twice", one, null, one); after("one deleted", gone, one); after("one with twenty ancestors", many, two)
        after("one that says less of itself than its history", one.copy(at = 3)); after("one from before guides merged", Version("x", 10, "a"), two); after("one at the least time", Version("x", Long.MIN_VALUE, "a"))
        fun of(name: String, path: String, vararg of: Version?) = a.ask(name, "of", "path" to path, "of" to of.map(::text)) { text(Version(guide = GuideHistory.of(path, *of))) }
        val long = Version("0123456789abcdef", 10, "a", guide = g(mapOf("b" to 3L), listOf("fedcba9876543210", "0123456789abzzzz", "v")))
        val none = Version("0011223344556677", 9, "c")
        for ((what, path) in listOf("a guide" to BOOK, "what is no guide" to "webs/1.json")) {
            of("the history of $what made over two", path, long, two); of("the history of $what made over one with none", path, long, none); of("the history of $what made over two with none", path, none, none.copy(at = 12)); of("the history of $what made over nothing", path, null, null)
            of("the history of $what made over one that was made over one with none", path, two.copy(guide = g(mapOf("" to 11L), emptyList())), none); of("the history of $what made over many", path, many, long)
            a.ask("what two of $what both came from", "common", "path" to path, "of" to listOf(text(long), text(two.copy(guide = g(emptyMap(), listOf("v", "0123456789ab", "fedcba9876543210")))))) { GuideHistory.common(path, long, two.copy(guide = g(emptyMap(), listOf("v", "0123456789ab", "fedcba9876543210")))) }
        }
        val returned = Version("x", 30, "a", guide = g(mapOf("b" to 20L, "a" to 10L), listOf("y", "x")))
        val beyond = Version("w", 31, "b", guide = g(mapOf("b" to 20L, "a" to 10L), listOf("y", "x")))
        for ((what, path) in listOf("a guide" to BOOK, "what is no guide" to "webs/1.json")) for ((of, o, t) in listOf(Triple("one that went back", returned, beyond), Triple("the other, of one that went back", beyond, returned)))
            a.ask("what two of $what both came from, asked of $of", "common", "path" to path, "of" to listOf(text(o), text(t))) { GuideHistory.common(path, o, t) }
        val pairs = listOf(
            one to two, one to two.copy(guide = null), one.copy(guide = null) to two, one to one.copy(device = "b"), one to two.copy(at = 7), one.copy(at = 9) to two, one.copy(at = 10) to two, gone to one, gone to gone.copy(device = "d", at = 90),
            one to two.copy(at = 8), one.copy(guide = g(emptyMap(), emptyList())) to two.copy(guide = g(emptyMap(), emptyList())), one.copy(at = Long.MIN_VALUE, guide = g(emptyMap(), emptyList())) to two,
        )
        a.ask("which edits went their own ways", "diverge", "of" to pairs.map { (x, y) -> listOf(text(x), text(y)) }) { pairs.map { (x, y) -> GuideHistory.diverge(x, y) } }

        fun resume(name: String, state: Map<String, Version>, published: Manifest?, here: Map<String, String>) =
            a.ask(name, "resume", "state" to texts(state), "published" to published?.let(::text), "here" to here) {
                texts(GuideHistory.resume(state, published, here.mapValues { LocalItem(it.value, 0) { ByteArray(0) } }))
            }
        val published = Version("y", 20, "a", guide = g(mapOf("a" to 10L), listOf("x")))
        val state = mapOf("webs/1.json" to one, BOOK to one, "ai/guides/deck-2.book.json" to two)
        resume("nothing published", state, null, mapOf(BOOK to "y"))
        for ((name, v, here) in listOf(
            Triple("published, and not remembered", published, "y"), Triple("published, not remembered, and edited since", published, "z"), Triple("put back as it was", published, "x"), Triple("another's edit", published.copy(device = "b"), "y"),
            Triple("one with no history", published.copy(guide = null), "y"), Triple("one no newer", published.copy(at = 10), "y"), Triple("one made without what is remembered", published.copy(guide = g(mapOf("a" to 9L), emptyList())), "y"),
            Triple("its deletion", published.copy(hash = "", deleted = true), "z"),
        )) {
            resume(name, state, Manifest("a", items = mapOf(BOOK to v, "webs/1.json" to v, "ai/guides/deck-9.book.json" to v)), mapOf(BOOK to here, "webs/1.json" to here, "ai/guides/deck-9.book.json" to here))
        }
        resume("one not held here", state, Manifest("a", items = mapOf(BOOK to published)), emptyMap())
        resume("one never agreed", emptyMap(), Manifest("a", items = mapOf(BOOK to published)), mapOf(BOOK to "z"))

        fun peers(name: String, state: Map<String, Version>, vararg of: Manifest) = a.ask(name, "peers", "state" to texts(state), "of" to of.map(::text), "me" to "a") { texts(GuideHistory.peers(of.toList(), state, "a").toSortedMap()) }
        fun m(d: String, v: Version, path: String = BOOK) = Manifest(d, items = mapOf(path to v))
        val ours = Version("y", 30, "a", guide = g(mapOf("a" to 10L), listOf("x")))
        val theirs = Version("z", 20, "b", guide = g(mapOf("a" to 10L), listOf("x")))
        peers("another's edit behind this one's", mapOf(BOOK to ours), m("a", ours), m("b", theirs))
        peers("two others' behind it, the later first", mapOf(BOOK to ours), m("b", theirs), m("c", theirs.copy(at = 25, device = "c")), m("a", ours))
        peers("two others' at one time", mapOf(BOOK to ours), m("c", theirs.copy(hash = "w", device = "c")), m("b", theirs), m("a", ours))
        peers("the same edit from two", mapOf(BOOK to ours), m("b", theirs), m("c", theirs.copy(hash = "w")), m("a", ours))
        peers("an edit already in this one", mapOf(BOOK to ours.copy(guide = g(mapOf("b" to 20L), emptyList()))), m("a", ours), m("b", theirs))
        peers("an edit that holds this one", mapOf(BOOK to ours), m("a", ours), m("b", theirs.copy(guide = g(mapOf("a" to 30L), emptyList()))))
        peers("a listing older than this device's last", mapOf(BOOK to ours), m("a", ours.copy(hash = "x", at = 10)), m("b", theirs.copy(at = 5, device = "a")))
        peers("a listing older than this device's last, and another's newer", mapOf(BOOK to ours), m("b", theirs.copy(at = 31)))
        peers("nothing listed", mapOf(BOOK to ours))
        peers("a file that is no guide", mapOf("webs/1.json" to ours), m("a", ours, "webs/1.json"), m("b", theirs, "webs/1.json"))
        peers("one that is no guide, taken from another", mapOf("webs/1.json" to ours.copy(device = "c")), m("a", ours.copy(device = "c"), "webs/1.json"), m("b", theirs, "webs/1.json"))
        peers("one that is no guide, a stale listing", mapOf("webs/1.json" to ours.copy(guide = g(mapOf("b" to 20L), emptyList()))), m("b", theirs, "webs/1.json"))
        peers("a guide agreed before guides merged", mapOf(BOOK to ours.copy(guide = null)), m("a", ours.copy(guide = null)), m("b", theirs))
        for ((i, w) in ParityStir.made("peers") { _, r -> listOf(List(1 + r.below(3)) { k -> Manifest(listOf("a", "b", "c")[k], items = world(r).first) } to r) }.withIndex()) {
            val (ms, r) = w
            // Mostly what this device had published itself, sometimes anything.
            val state = world(r).first.mapValues { (p, v) -> if (r.below(3) > 0) ms[0].items[p] ?: v else v }
            peers("drawn $i", state, *ms.toTypedArray())
            resume("drawn state $i", state, ms[0], world(r).second.mapValues { it.value.hash })
        }
    }

    private fun documents(a: Asking) {
        fun <T> read(kind: String, s: KSerializer<T>, docs: List<String>) {
            for (d in docs + ParityStir.documents("sync $kind", docs)) a.ask("a $kind read and written", kind, "text" to d) { runCatching { Sync.json.encodeToString(s, Sync.json.decodeFromString(s, d)) }.getOrNull() }
        }
        read("version", Version.serializer(), listOf(
            "{}", "{\"hash\":\"a\",\"at\":100,\"device\":\"desk\"}", "{\"hash\":null}", "{\"guide\":null}", "{\"guide\":{}}", "{\"guide\":{\"seen\":{\"a\":1,\"b\":\"2\"},\"bases\":[\"x\"],\"later\":1},\"later\":[2]}", "{\"at\":1.5}", "{\"deleted\":\"true\"}", "[]", "",
        ))
        read("manifest", Manifest.serializer(), listOf(
            "{}", "{\"device\":\"a\"}", "{\"device\":\"a\",\"name\":\"Desk\",\"at\":5,\"items\":{\"p\":{\"hash\":\"x\",\"at\":3,\"device\":\"b\",\"deleted\":false},\"q\":{\"deleted\":true,\"guide\":{\"seen\":{\"a\":7}}}},\"format\":2}", "{\"device\":\"a\",\"items\":null}", "{\"device\":\"a\",\"items\":{\"p\":null}}",
        ))
        read("state", SyncState.serializer(), listOf("{}", "{\"device\":\"a\"}", "{\"device\":\"a\",\"items\":{\"b\":{},\"a\":{\"at\":2}},\"lastSync\":9}", "{\"device\":7}"))
    }

    private fun caches(a: Asking) {
        val one = Manifest("a", at = 1)
        val two = Manifest("a", at = 2)
        val puts = listOf(Triple("a.json", "s1", one), Triple("a.json", "s2", two), Triple("b.json", null, one), Triple("a.json", null, two))
        a.ask("a manifest kept under its stamp", "cache", "puts" to puts.map { (n, s, m) -> listOf(n, s, text(m)) }, "asks" to listOf("s1", "s2", null)) {
            val c = ManifestCache()
            puts.map { (n, s, m) -> c.put(n, s, m); listOf("s1", "s2", null).map { stamp -> c.get(n, stamp)?.at } }
        }
    }

    // ---- sync-json-merge -----------------------------------------------------------------------------------------------

    private val json = Json { }
    private fun obj(text: String) = json.parseToJsonElement(text) as JsonObject

    private fun merges() = lane("sync-json-merge", "JsonMerge.threeWay") { a ->
        fun ask(name: String, b: String?, l: String, r: String, depth: Int = 2) {
            for (newer in listOf(true, false)) a.ask("$name, ${if (newer) "here" else "there"} the newer", "merge", "base" to b, "local" to l, "remote" to r, "newer" to newer, "depth" to depth) {
                JsonMerge.threeWay(b?.let(::obj), obj(l), obj(r), newer, depth).toString()
            }
        }
        val base = "{\"theme\":\"PAPER\",\"foil\":\"holo\",\"covers\":{\"a\":[1],\"b\":[2]},\"n\":1}"
        ask("a key changed on each side", base, base.replace("PAPER", "INK"), base.replace("holo", "none"))
        ask("one key changed on both", base, base.replace("PAPER", "INK"), base.replace("PAPER", "MATERIAL"))
        ask("a key added on each side", base, base.dropLast(1) + ",\"x\":1}", base.dropLast(1) + ",\"y\":{\"z\":null}}")
        ask("a key taken out on one side", base, "{\"theme\":\"PAPER\",\"covers\":{\"a\":[1],\"b\":[2]},\"n\":1}", base)
        ask("a key taken out on one side and changed on the other", base, "{\"foil\":\"holo\",\"covers\":{},\"n\":1}", base.replace("PAPER", "INK"))
        ask("a key taken out on both", base, "{\"n\":1}", "{\"n\":2}")
        ask("one level down", base, base.replace("[1]", "[1,3]"), base.replace("\"b\":[2]", "\"c\":[4]"))
        ask("one level down, the same key", base, base.replace("[1]", "[1,3]"), base.replace("[1]", "[5]"))
        ask("two levels down is one value", "{\"a\":{\"b\":{\"c\":1,\"d\":1}}}", "{\"a\":{\"b\":{\"c\":2,\"d\":1}}}", "{\"a\":{\"b\":{\"c\":1,\"d\":2}}}")
        ask("three levels looked at", "{\"a\":{\"b\":{\"c\":1,\"d\":1}}}", "{\"a\":{\"b\":{\"c\":2,\"d\":1}}}", "{\"a\":{\"b\":{\"c\":1,\"d\":2}}}", 3)
        ask("one level looked at", base, base.replace("[1]", "[1,3]"), base.replace("\"b\":[2]", "\"c\":[4]"), 1)
        ask("a group new on both sides", "{\"n\":1}", "{\"n\":1,\"a\":{\"x\":1}}", "{\"n\":1,\"a\":{\"y\":2}}")
        ask("no base", null, base, base.replace("PAPER", "INK").replace("[1]", "[9]"))
        ask("an object where there was none", "{\"a\":1}", "{\"a\":{\"x\":1}}", "{\"a\":{\"y\":1}}")
        ask("an object against a value", "{\"a\":{\"x\":1}}", "{\"a\":{\"x\":2}}", "{\"a\":3}")
        // Lists of things with ids (B143), and what looks like one and is none.
        fun things(of: String) = "{\"games\":[" + of.split(' ').filter { it.isNotEmpty() }.joinToString(",") { val (id, n) = it.split('=').let { (it + "0").take(2) }; "{\"id\":\"$id\",\"n\":$n,\"in\":{\"${n}x\":1}}" } + "]}"
        for ((name, b, l, r) in listOf(
            listOf("one added on each side", "a b", "a b here", "a b there"), listOf("one added before the others, and one between", "a b", "here a b", "a there b"), listOf("one taken out here", "a b c", "a c", "a b c there"),
            listOf("one taken out on both", "a b c", "a c", "a c d"), listOf("one taken out here and changed there", "a b", "a", "a b=2"), listOf("one changed on each side", "a b", "a=1 b", "a b=2"), listOf("one changed on both", "a b", "a=1 b", "a=2 b"),
            listOf("the same one added on both, each its own way", "a", "a n=1", "a n=2"), listOf("another order", "a b c", "c b a", "a b c there"), listOf("everything taken out here", "a b", "", "a b there"), listOf("two that are one", "a b", "a a", "a b there"),
        )) ask("a list of things: $name", things(b), things(l), things(r))
        ask("a list of things, with no base", null, things("a here"), things("a there"))
        ask("a list of things, looked at one level", things("a b"), things("a=1 b"), things("a b=2 there"), 1)
        ask("a list of things, two levels down", "{\"p\":${things("a b")}}", "{\"p\":${things("a=1 b here")}}", "{\"p\":${things("a b=2 there")}}")
        for ((name, one) in listOf("a number" to "{\"id\":3}", "nothing" to "{\"id\":null}", "none" to "{\"n\":1}", "itself a word" to "\"a\""))
            ask("a list of things, the id of one $name", things("a"), things("a here"), things("a there").replace("]", ",$one]"))
        ask("a list of things, the base another kind of thing", "{\"games\":[1,2]}", things("a here"), things("a there"))
        ask("the order of the keys", "{\"z\":1,\"y\":1}", "{\"b\":1,\"a\":1}", "{\"c\":1,\"a\":2,\"z\":2}")
        ask("a number written two ways", "{\"a\":1}", "{\"a\":1.0}", "{\"a\":1}")
        ask("a null is a value", "{\"a\":1}", "{\"a\":null}", "{\"a\":1}")
        val seeds = listOf(base, base.replace("[1]", "[1,3]").replace("PAPER", "INK"), base.replace("\"b\":[2]", "\"c\":[4]").replace("holo", "none"))
        for ((i, w) in ParityStir.documents("json merge", seeds).windowed(3).withIndex()) if (w.all { it.startsWith("{") }) ask("shaken $i", w[0], w[1], w[2])
    }

    // ---- sync-files ----------------------------------------------------------------------------------------------------

    private fun files() = lane("sync-files", "SyncMerges' entries, reports and schedules") { a ->
        fun both(name: String, op: String, b: String?, m: String, t: String, merge: (ByteArray?, ByteArray, ByteArray, Boolean) -> ByteArray?) {
            for (newer in listOf(true, false)) for ((way, x, y) in listOf(Triple("", m, t), Triple(", the other way", t, m))) {
                a.ask("$name$way, ${if (newer) "here" else "there"} the newer", op, "base" to b, "mine" to x, "theirs" to y, "newer" to newer) { outcome { merge(b?.encodeToByteArray(), x.encodeToByteArray(), y.encodeToByteArray(), newer)?.decodeToString() } }
            }
        }
        val memory = "# What Ai knows\nKept short.\n\n- Plays a Fox deck\n- Goes first\n- Likes short answers\n"
        val notes = listOf(
            Triple("each side added one", memory, memory + "- Plays on Fridays\n" to memory + "- Has two decks\n"),
            Triple("one took one out", memory, memory.replace("- Goes first\n", "") to memory + "- Has two decks\n"),
            Triple("one changed what the other took out", memory, memory.replace("- Goes first\n", "") to memory.replace("Goes first", "Goes second")),
            Triple("both added the same", memory, memory + "- New\n- Own\n" to memory + "- Other\n- New\n- Other\n"),
            Triple("no base", null, memory to memory.replace("- Goes first\n", "- Goes second\n")),
            Triple("a heading of its own", memory, memory.replace("Kept short.", "Mine") to memory.replace("# What", "# All")),
            Triple("one said twice here", memory, memory + "- Goes first\n- Twice\n- Twice\n" to memory),
            Triple("an entry on two lines", memory, memory + "- One\n  and more\n" to memory + "* One and more\n"),
            Triple("a file with no entry", memory, "# Only a heading\n" to memory), Triple("an empty file", memory, "" to memory), Triple("a base with none", "", memory to "- a\n"),
        )
        for ((name, b, sides) in notes) both("memory: $name", "entries", b, sides.first, sides.second) { x, y, z, n -> SyncMerges.entries(x, y, z, n) }
        val memories = notes.flatMap { listOfNotNull(it.second, it.third.first, it.third.second) }
        for ((i, w) in ParityStir.texts("memory files", memories, listOf("- ", "\n- Goes first\n", "\n", "# ", "* ", "  more", "- Has two decks\n")).windowed(3).withIndex()) both("shaken memory $i", "entries", w[0].takeIf { i % 5 > 0 }, w[1], w[2]) { x, y, z, n -> SyncMerges.entries(x, y, z, n) }

        fun report(at: Long, started: Long = at - 5, more: String = "", mode: String = "tune") = "{\"deckId\":\"d\",\"deckName\":\"Fox\",\"mode\":\"$mode\",\"at\":$at,\"startedAt\":$started$more}"
        val reports = listOf(
            "[${report(10)},${report(30)}]" to "[${report(20)},${report(10)}]", "[${report(10, 1)}]" to "[${report(10, 2)}]", "[${report(10, 1, mode = "study")}]" to "[${report(10, 1, mode = "principles")}]", "[]" to "[${report(3)}]",
            "not json" to "[${report(3)},${report(1)}]", "" to "", "[${report(3)},{\"at\":[]}]" to "[${report(4)}]", "[${report(7, 7, ",\"later\":{\"x\":1}")}]" to "[]", "[{\"at\":3}]" to "[${report(4)}]", "[${report(8, 1, ",\"summary\":\"Went well\",\"understanding\":70,\"questions\":[{\"question\":\"q\",\"answer\":\"a\"}],\"startedAt\":2")}]" to "[${report(8, 2)},${report(2)}]",
        )
        for ((i, r) in reports.withIndex()) both("reports ${i + 1}", "reports", null, r.first, r.second) { _, y, z, _ -> SyncMerges.reports(y, z) }
        for ((i, w) in ParityStir.documents("report files", reports.flatMap { it.toList() }).windowed(2).withIndex()) both("shaken reports $i", "reports", null, w[0], w[1]) { _, y, z, _ -> SyncMerges.reports(y, z) }

        val profile = "\"profile\":{}"
        fun s(id: String, more: String = "", brief: String = "Study the field") = "{\"id\":\"$id\",\"brief\":\"$brief\",$profile,\"everyMinutes\":1440,\"desk\":\"desk-1\"$more}"
        fun list(vararg of: String) = "[${of.joinToString(",")}]"
        val base = list(s("a"), s("b"))
        val schedules = listOf(
            Triple("each side added one", base, list(s("a"), s("b"), s("c")) to list(s("d"), s("a"), s("b"))), Triple("one taken out", base, list(s("a")) to list(s("a"), s("b", ",\"lastRun\":9"))),
            Triple("a run on one side", base, list(s("a", ",\"lastRun\":50,\"lastConversation\":\"c5\""), s("b")) to list(s("a", ",\"lastRun\":40,\"lastConversation\":\"c4\""), s("b"))),
            Triple("a run at one time on both", base, list(s("a", ",\"lastRun\":50,\"lastConversation\":\"c5\""), s("b")) to list(s("a", ",\"lastRun\":50,\"lastConversation\":\"c4\""), s("b"))),
            Triple("paused on one side", base, list(s("a", ",\"paused\":true"), s("b")) to base), Triple("paused since the start, let go on one side", list(s("a", ",\"paused\":true")), list(s("a")) to list(s("a", ",\"paused\":true"))),
            Triple("paused on one side, no base", null, list(s("a", ",\"paused\":true")) to list(s("a", ",\"lastRun\":5"))), Triple("paused on both", base, list(s("a", ",\"paused\":true"), s("b")) to list(s("a", ",\"paused\":true,\"lastRun\":3"), s("b"))),
            Triple("a brief of its own on each", base, list(s("a", brief = "Zeal"), s("b")) to list(s("a", ",\"lastRun\":8", "Alpha"), s("b"))), Triple("a brief changed on one side alone", list(s("a", brief = "Zeal"), s("b")), list(s("a", brief = "Alpha"), s("b")) to list(s("a", ",\"lastRun\":8,\"paused\":true", "Zeal"), s("b"), s("c"))),
            Triple("one id twice", base, list(s("a"), s("a", brief = "Again"), s("b")) to list(s("a", brief = "First"), s("a", brief = "Last"), s("b"))),
            Triple("a side that does not read", base, "{}" to base), Triple("an entry that does not read", base, list(s("a"), "{\"id\":\"c\"}") to base), Triple("a base that does not read", "x", list(s("a")) to list(s("b"))), Triple("a newer build's words", base, list(s("a", ",\"later\":[1]"), s("b")) to list(s("a", ",\"deskName\":\"Desk\""))),
            Triple("nothing", null, "[]" to "[]"),
            // A clock that stood ahead put right on one side (B418).
            Triple("a run put back from a clock ahead", list(s("a", ",\"lastRun\":900,\"lastConversation\":\"c9\",\"createdAt\":800")), list(s("a", ",\"lastRun\":50,\"lastConversation\":\"c9\",\"createdAt\":50")) to list(s("a", ",\"lastRun\":900,\"lastConversation\":\"c9\",\"createdAt\":800"))),
            Triple("a run put back, and one there since", list(s("a", ",\"lastRun\":900")), list(s("a", ",\"lastRun\":50")) to list(s("a", ",\"lastRun\":60"))),
        )
        for ((name, b, sides) in schedules) both("schedules: $name", "schedules", b, sides.first, sides.second) { x, y, z, _ -> SyncMerges.schedules(x, y, z) }
        val whole = Schedules.write(listOf(json.decodeFromString(Schedule.serializer(), s("a", ",\"deskName\":\"Desk\",\"createdAt\":4"))))
        for ((i, w) in ParityStir.made("schedules") { _, r ->
            fun one(id: String) = s(id, listOf(",\"paused\":true", ",\"lastRun\":${r.below(4)}", ",\"lastConversation\":\"c${r.below(3)}\"", ",\"createdAt\":${r.below(3)}", ",\"deskName\":\"D${r.below(2)}\"").filter { r.below(3) == 0 }.joinToString(""), listOf("Alpha", "Zeal", "Study the field")[r.below(3)])
            fun file() = list(*listOf("a", "b", "c", "d").filter { r.below(4) > 0 }.map(::one).toTypedArray())
            listOf(Triple(if (r.below(5) == 0) null else file(), file(), file()))
        }.withIndex()) both("drawn schedules $i", "schedules", w.first, w.second, w.third) { x, y, z, _ -> SyncMerges.schedules(x, y, z) }
        for ((i, w) in ParityStir.documents("schedule files", schedules.flatMap { listOfNotNull(it.second, it.third.first, it.third.second) } + whole).windowed(3).withIndex()) both("shaken schedules $i", "schedules", w[0], w[1], w[2]) { x, y, z, _ -> SyncMerges.schedules(x, y, z) }
    }

    // ---- sync-guide-merge ----------------------------------------------------------------------------------------------

    private const val FIRST = "{\"title\":\"First\",\"chapters\":[{\"title\":\"Plan\",\"id\":\"plan\",\"sections\":[{\"title\":\"Open\",\"id\":\"s\",\"blocks\":[{\"id\":\"a\",\"type\":\"text\",\"text\":\"One\"},{\"id\":\"b\",\"type\":\"text\",\"text\":\"Two\"},{\"id\":\"c\",\"type\":\"text\",\"text\":\"Three\"}]}]},{\"title\":\"Lines\",\"id\":\"lines\",\"sections\":[]}]}"

    /** The guide in three places at once, for what is shaken: every kind of field the merge treats apart. */
    val books = listOf(
        FIRST, FIRST.replace("One", "Changed here"), FIRST.replace("Two", "Changed there").replace("\"title\":\"First\"", "\"title\":\"First\",\"updatedAt\":7,\"sources\":[\"S\"]"),
        FIRST.replace("\"title\":\"First\"", "\"title\":\"New\",\"cardAliases\":{\"A\":\"Card A\",\"b\":\"B\"},\"archetypes\":{\"Fox\":\"Foxes\"},\"updatedAt\":9,\"sources\":[\"S\",\"T\"]"),
        FIRST.replace("{\"id\":\"b\"", "{\"id\":\"n\",\"type\":\"future\",\"extra\":{\"x\":1,\"y\":[2]}},{\"id\":\"b\""), FIRST.replace("\"cardAliases\"", "\"x\"").replace("\"text\":\"Three\"", "\"text\":\"Three\",\"label\":\"Why\""),
    )
    val marks = listOf(
        "{\"version\":1,\"marks\":[{\"block\":\"a\",\"note\":\"Old\",\"at\":3},{\"block\":\"b\",\"highlight\":true}]}", "{\"version\":1,\"marks\":[{\"block\":\"a\",\"note\":\"New\",\"ticks\":[1],\"got\":[2],\"at\":5},{\"future\":true}]}",
        "{\"version\":2,\"marks\":[{\"block\":\"a\",\"note\":\"Old\",\"highlight\":true,\"ticks\":[2],\"missed\":[3,2],\"at\":7},{\"block\":\"b\",\"highlight\":true},{\"block\":\"c\",\"note\":\"Third\"}]}",
        "{\"version\":1,\"marks\":[],\"reviewScope\":\"TCG\",\"reviews\":{\"a\":{\"hash\":\"v1\",\"status\":\"AUTHOR\"},\"b\":{\"hash\":\"v1\",\"status\":\"EXTERNAL\",\"reviewer\":\"one\"}}}",
        "{\"version\":1,\"marks\":[],\"reviewScope\":\"TCG\",\"reviews\":{\"a\":{\"hash\":\"v1\",\"status\":\"CORRECTED\"},\"c\":{\"hash\":\"v2\",\"status\":\"AUTHOR\"}}}",
    )

    private fun guides() = lane("sync-guide-merge", "GuideMerge.read and merge") { a ->
        fun ask(name: String, rule: ConflictRule, b: String?, m: String, t: String) {
            for (newer in listOf(true, false)) for ((way, x, y) in listOf(Triple("", m, t), Triple(", the other way", t, m))) {
                a.ask("$name$way, ${if (newer) "here" else "there"} the newer", "merge", "rule" to rule.name, "base" to b, "mine" to x, "theirs" to y, "newer" to newer) {
                    outcome { SyncMerges.guide(rule, b?.encodeToByteArray(), x.encodeToByteArray(), y.encodeToByteArray(), newer).let { listOf(it.bytes.decodeToString(), it.recover) } }
                }
            }
        }
        fun book(name: String, b: String?, m: String, t: String) = ask("a book: $name", ConflictRule.GUIDE_BOOK, b, m, t)
        fun note(name: String, b: String?, m: String, t: String) = ask("marks: $name", ConflictRule.GUIDE_NOTES, b, m, t)
        val one = FIRST.replace("One", "Changed here")
        val two = FIRST.replace("Two", "Changed there")
        fun top(more: String) = FIRST.replace("\"title\":\"First\"", "\"title\":\"First\",$more")
        book("a block each", FIRST, one, two)
        book("one block, both", FIRST, one, FIRST.replace("One", "Changed there").replace("Two", "And this"))
        book("the same edit", FIRST, one, one)
        book("the same edit, its keys in another order", FIRST, one, one.replace("{\"id\":\"a\",\"type\":\"text\",\"text\":\"Changed here\"}", "{\"text\":\"Changed here\",\"id\":\"a\",\"type\":\"text\"}"))
        book("no base", null, one, two)
        book("a base that does not read", "{", one, two)
        book("a base that does not read, and nothing competing", "{", top("\"later\":1"), top("\"sources\":[\"A\"]"))
        book("a removal of what the other changed", FIRST, "{\"title\":\"First\"}", one)
        book("a removal beside a new title", FIRST, "{\"title\":\"First\"}", FIRST.replace("First", "Renamed"))
        book("a block taken out, and changed there", FIRST, FIRST.replace("{\"id\":\"a\",\"type\":\"text\",\"text\":\"One\"},", ""), one)
        book("a block taken out, and left there", FIRST, FIRST.replace("{\"id\":\"a\",\"type\":\"text\",\"text\":\"One\"},", ""), two)
        book("a block made another kind", FIRST, FIRST.replace("\"type\":\"text\",\"text\":\"One\"", "\"type\":\"quote\",\"text\":\"One\""), one)
        book("a chapter made another kind", FIRST, FIRST.replace("\"id\":\"plan\"", "\"id\":\"plan\",\"type\":\"x\""), FIRST.replace("\"id\":\"plan\"", "\"id\":\"plan\",\"type\":\"y\""))
        val block = { id: String -> "{\"id\":\"$id\",\"type\":\"text\",\"text\":\"New $id\"}" }
        fun at(before: String, vararg ids: String) = FIRST.replace("{\"id\":\"$before\"", ids.joinToString("") { block(it) + "," } + "{\"id\":\"$before\"")
        book("new blocks in one place", FIRST, at("b", "m1", "m2"), at("b", "t1", "t2"))
        book("new blocks first", FIRST, at("a", "m1"), at("a", "t1"))
        book("new blocks each its own place", FIRST, at("c", "m1"), at("b", "t1"))
        book("a new block after one taken out", FIRST, FIRST.replace("{\"id\":\"b\",\"type\":\"text\",\"text\":\"Two\"},", ""), at("c", "t1"))
        book("the same new id with other words", FIRST, at("b", "n"), at("b", "n").replace("New n", "Other"))
        val moved = FIRST.replace("{\"id\":\"a\",\"type\":\"text\",\"text\":\"One\"},{\"id\":\"b\",\"type\":\"text\",\"text\":\"Two\"},{\"id\":\"c\",\"type\":\"text\",\"text\":\"Three\"}", "{\"id\":\"c\",\"type\":\"text\",\"text\":\"Three\"},{\"id\":\"a\",\"type\":\"text\",\"text\":\"One\"},{\"id\":\"b\",\"type\":\"text\",\"text\":\"Two\"}")
        val turned = FIRST.replace("{\"id\":\"a\",\"type\":\"text\",\"text\":\"One\"},{\"id\":\"b\",\"type\":\"text\",\"text\":\"Two\"}", "{\"id\":\"b\",\"type\":\"text\",\"text\":\"Two\"},{\"id\":\"a\",\"type\":\"text\",\"text\":\"One\"}")
        book("moved on one side, changed on the other", FIRST, moved, two)
        book("moved on one side, one added on the other", FIRST, moved, at("b", "t1"))
        book("moved on both, each its own way", FIRST, moved, turned)
        book("moved on both alike", FIRST, moved.replace("One", "Here"), moved.replace("Two", "There"))
        book("chapters made two kinds, and more", FIRST, FIRST.replace("\"id\":\"plan\"", "\"id\":\"plan\",\"type\":\"x\"").replace("One", "Here"), FIRST.replace("\"id\":\"plan\"", "\"id\":\"plan\",\"type\":\"y\"").replace("Two", "There"))
        book("the same new block, in two places", FIRST, at("a", "n"), at("c", "n"))
        book("no id on a block", FIRST, FIRST.replace("\"id\":\"a\",", "").replace("One", "Here"), two)
        book("an id that is blank", FIRST, one.replace("\"id\":\"a\"", "\"id\":\" \""), two)
        book("an id that is a number", FIRST, one.replace("\"id\":\"a\"", "\"id\":7"), two)
        book("one id twice", FIRST, one.replace("\"id\":\"b\"", "\"id\":\"a\""), two)
        book("a chapter with no id", FIRST, one.replace("\"id\":\"plan\",", ""), two)
        book("titles and front matter", FIRST, FIRST.replace("\"First\"", "\"Mine\""), top("\"bigIdea\":\"There\""))
        book("when it was written", top("\"updatedAt\":3"), top("\"updatedAt\":9"), top("\"updatedAt\":12"))
        book("when it was written, in a text", top("\"updatedAt\":3"), top("\"updatedAt\":\"9\""), top("\"updatedAt\":\" 12 \""))
        book("one time, written two ways", top("\"updatedAt\":3"), top("\"updatedAt\":9"), top("\"updatedAt\":\"9\""))
        book("a list against a text", top("\"sources\":[\"A\"]"), top("\"sources\":[\"A\",\"B\"]"), top("\"sources\":\"C\""))
        book("a list against a text, with no base", null, top("\"sources\":[\"A\",\"B\"]"), top("\"sources\":\"C\""))
        book("a later build's field on both, new", FIRST, top("\"later\":{\"x\":1}"), top("\"later\":{\"y\":1}"))
        // The words a book, a mark and the notes read in a way of their own, where they mean nothing of the kind.
        val inside = { n: Int -> "{\"updatedAt\":$n,\"sources\":[\"s$n\"],\"got\":[$n],\"missed\":[1],\"reviews\":{\"r\":$n},\"reviewScope\":\"$n\",\"cardAliases\":{\"${if (n == 2) "Fox" else "FOX"}\":\"$n\"},\"version\":$n,\"at\":$n,\"ticks\":[$n]}" }
        book("words that mean something elsewhere", top("\"later\":${inside(1)}"), top("\"later\":${inside(3)}"), top("\"later\":${inside(2)}"))
        book("words that mean something elsewhere, on the book", top(inside(1).drop(1).dropLast(1)), top(inside(3).drop(1).dropLast(1)), top(inside(2).drop(1).dropLast(1)))
        book("a chapter's own aliases", FIRST.replace("\"id\":\"plan\"", "\"id\":\"plan\",\"cardAliases\":{\"FOX\":\"1\"}"), FIRST.replace("\"id\":\"plan\"", "\"id\":\"plan\",\"cardAliases\":{\"Fox\":\"2\"}"), FIRST.replace("\"id\":\"plan\"", "\"id\":\"plan\",\"cardAliases\":{\"fox\":\"3\"}"))
        book("one archetype written two ways", null, top("\"archetypes\":{\"Fox\":\"Foxes\"}"), top("\"archetypes\":{\" FOX \":\"Others\"}"))
        book("a time that is none", FIRST, top("\"updatedAt\":9"), top("\"later\":1"))
        book("sources", top("\"sources\":[\"A\",\"B\"]"), top("\"sources\":[\"A\",\"C\"]"), top("\"sources\":[\"B\",\"A\",\"D\",\"D\"]"))
        book("sources with no base", null, top("\"sources\":[\"A\",\"C\"]"), top("\"sources\":[\"B\"]"))
        book("sources only here", FIRST, top("\"sources\":[\"A\",\"C\"]"), top("\"sources\":[]"))
        book("names each side added", FIRST, top("\"cardAliases\":{\"A\":\"Card A\"},\"archetypes\":{\"Fox\":\"Foxes\"}"), top("\"cardAliases\":{\"B\":\"Card B\"},\"archetypes\":{\"Owl\":\"Owls\"}"))
        book("one name written two ways", null, top("\"cardAliases\":{\"Jack\u2019s\":\"Name\"}"), top("\"cardAliases\":{\" jack's \":\"Other\"}"))
        book("one name written two ways, one meaning", top("\"cardAliases\":{\"JACK'S\":\"Name\"}"), top("\"cardAliases\":{\"Jack\u2019s\":\"Name\",\"x\":\"y\"}"), top("\"cardAliases\":{\"jack's\":\"Name\",\"JACK's\":\"Late\"}"))
        book("a name taken out", top("\"cardAliases\":{\"A\":\"Card A\",\"B\":\"b\"}"), top("\"cardAliases\":{\"B\":\"b\"}"), top("\"cardAliases\":{\"A\":\"Card A\",\"B\":\"c\"}"))
        book("roles, which are one value", FIRST, top("\"roles\":[{\"name\":\"Starters\"}]"), top("\"roles\":[{\"name\":\"Extenders\"}]"))
        book("a later build's field, one level down and two", top("\"later\":{\"x\":{\"p\":1,\"q\":1},\"y\":1}"), top("\"later\":{\"x\":{\"p\":2,\"q\":1},\"y\":1}"), top("\"later\":{\"x\":{\"p\":1,\"q\":2},\"y\":3}"))
        book("a later build's field, an object on one side", top("\"later\":3"), top("\"later\":{\"x\":1}"), top("\"later\":{\"y\":1}"))
        book("a later build's list", top("\"later\":[1]"), top("\"later\":[1,2]"), top("\"later\":[3]"))
        book("chapters that are none", "{\"title\":\"T\",\"chapters\":[]}", "{\"title\":\"T\"}", "{\"title\":\"T\",\"chapters\":[{\"title\":\"C\",\"id\":\"c\"}]}")
        book("a side that does not read", FIRST, "{\"title\":\"\"}", one)
        book("neither side reads", FIRST, "[]", "{\"title\":3}")
        val base = marks[0]
        note("fields of one mark", base, marks[1], marks[2])
        note("one grade, both ways", base, marks[1], marks[2].replace("[3,2]", "[2]"))
        note("a grade put right on both", base.replace("\"at\":3", "\"at\":3,\"missed\":[2]"), marks[1], marks[1].replace("\"got\":[2]", "\"missed\":[2,2],\"got\":[4]"))
        note("a grade taken away", base.replace("\"at\":3", "\"at\":3,\"got\":[1,2]"), marks[1].replace("\"got\":[2]", "\"got\":[1]"), base.replace("\"at\":3", "\"at\":4,\"got\":[1,2,5]"))
        note("no base", null, marks[1], marks[2])
        note("a mark taken out", base, "{\"version\":1,\"marks\":[]}", base.replace("true", "false"))
        note("one block marked twice", base, marks[1].replace("{\"future\":true}", "{\"block\":\"a\"}"), marks[2])
        note("marks in another order", base, "{\"version\":1,\"marks\":[{\"block\":\"b\",\"highlight\":true},{\"block\":\"a\",\"note\":\"Old\",\"at\":3}]}", base.replace("Old", "New"))
        note("reviews of two units", marks[3], marks[4], marks[3])
        note("one review, both ways", marks[3], marks[4], marks[3].replace("\"hash\":\"v1\",\"status\":\"AUTHOR\"", "\"hash\":\"v1\",\"status\":\"VERIFIED\""))
        note("a review from each, no base", null, marks[3].replace("\"b\"", "\"d\""), marks[4].replace("CORRECTED", "AUTHOR"))
        note("two scopes", marks[3], marks[4].replace("TCG", "OCG"), marks[3].replace("TCG", "GOAT"))
        note("a scope changed on one side", marks[3], marks[4].replace("TCG", "OCG"), marks[3])
        note("a build that knows no reviews", marks[3], marks[1], marks[3].replace("[]", "[{\"block\":\"z\"}]"))
        note("a build that knows no reviews on both", marks[3], marks[1], base)
        note("reviews cleared on one side", marks[3], "{\"version\":1,\"marks\":[],\"reviewScope\":\"TCG\",\"reviews\":{}}", marks[4])
        note("reviews a later build keeps in a list", marks[3], marks[3].replace("{\"a\":{\"hash\":\"v1\",\"status\":\"AUTHOR\"},\"b\":{\"hash\":\"v1\",\"status\":\"EXTERNAL\",\"reviewer\":\"one\"}}", "[1]"), marks[3])
        note("reviews in a list on both", marks[3], marks[0].dropLast(1) + ",\"reviews\":[1]}", marks[0].dropLast(1) + ",\"reviews\":[2]}")
        note("reviews with no scope", base, base.dropLast(1) + ",\"reviews\":{\"a\":1}}", base.dropLast(1) + ",\"reviews\":{\"b\":1}}")
        note("a scope with no reviews", base, base.dropLast(1) + ",\"reviewScope\":\"TCG\"}", marks[1])
        note("a version", base, base.replace("\"version\":1", "\"version\":3"), base.replace("\"version\":1", "\"version\":2").replace("Old", "New"))
        note("a later version on the older side", base, base.replace("\"version\":1", "\"version\":2"), base.replace("\"version\":1", "\"version\":3"))
        val three = { of: String -> "{\"version\":1,\"marks\":[${of.map { "{\"block\":\"$it\",\"note\":\"n\",\"at\":1}" }.joinToString(",")}]}" }
        note("marks moved on both, each its own way", three("abc"), three("bac"), three("acb"))
        note("a mark's time, the later on the older side", three("a"), three("a").replace("\"at\":1", "\"at\":7,\"x\":1"), three("a").replace("\"at\":1", "\"at\":5,\"y\":1"))
        note("a mark's ticks against a number", three("a"), three("a").replace("\"at\":1", "\"at\":1,\"ticks\":[1]"), three("a").replace("\"at\":1", "\"at\":1,\"ticks\":3"))
        note("marks that are no list", base, "{\"version\":1,\"marks\":{}}", marks[2])

        fun read(name: String, rule: ConflictRule, of: List<String>) = of.forEachIndexed { i, t -> a.ask("$name ${i + 1}", "read", "rule" to rule.name, "text" to t) { GuideMerge.read(rule, t.encodeToByteArray())?.toString() } }
        read("a book read", ConflictRule.GUIDE_BOOK, listOf(
            FIRST, "{\"title\":\" \"}", "{\"title\":7}", "{}", "[1]", "", "{\"title\":\"T\",\"chapters\":3}", "{\"title\":\"T\",\"chapters\":[3]}", "{\"title\":\"T\",\"chapters\":[{\"title\":\"C\",\"sections\":[{\"title\":\"S\",\"blocks\":\"lost\"}]}]}",
            "{\"title\":\"T\",\"chapters\":[{\"title\":\"C\",\"sections\":[{\"title\":\"S\",\"blocks\":[{\"id\":\"a\"}]}]}]}", "{\"title\":\"T\",\"chapters\":[{\"title\":\"C\",\"sections\":[{\"title\":\"S\",\"blocks\":[{\"type\":\"text\"},{\"id\":\"a\"}]}]}]}", "{\"title\":\"T\",\"chapters\":[{\"title\":\"C\",\"sections\":[{\"title\":\"S\",\"blocks\":[{\"type\":\" \"}]}]}]}", "{\"title\":\"T\",\"chapters\":[{\"title\":\"C\",\"sections\":[{\"title\":\"S\",\"blocks\":[4]}]}]}",
            "{\"title\":\"T\",\"chapters\":[{\"title\":\"C\",\"sections\":[{\"title\":\"S\"}]}]}", "{\"title\":\"T\",\"chapters\":[{\"title\":\"C\"}]}", "{\"title\":\"T\",\"chapters\":[{\"title\":\"C\",\"sections\":[{\"title\":\"S\",\"blocks\":[{\"type\":\"new\",\"n\":1.50}]}]}]}",
        ))
        read("marks read", ConflictRule.GUIDE_NOTES, listOf(marks[0], "{\"marks\":[]}", "{\"marks\":3}", "{}", "[]", "{\"marks\":[1,{\"x\":\"\\ud83c\\udccf\"}]}"))
        a.ask("bytes that are no text", "bytes", "hex" to "7b226d61726b73223a5b5d2c2261223a22ff227d") { GuideMerge.read(ConflictRule.GUIDE_NOTES, ParityJson.unhex("7b226d61726b73223a5b5d2c2261223a22ff227d"))?.toString() }

        for ((i, w) in ParityStir.documents("guide books", books).windowed(3).withIndex()) book("shaken $i", w[0].takeIf { i % 6 > 0 }, w[1], w[2])
        // The same guide carelessly written, by one, by the other or by both: names blank or padded, items twice.
        for ((kind, seeds) in listOf("book" to books, "marks" to marks)) for ((i, w) in ParityStir.made("a careless $kind") { _, r ->
            val s = seeds[r.below(seeds.size)]
            val kept = if (r.below(2) == 0) setOf("type", "chapters", "sections") else setOf("type", "id", "block", "chapters", "sections")
            fun one(): String = if (r.below(4) == 0) ParityStir.document(r, s, 1) else ParityStir.loosened(r, s, kept)
            listOf(Triple(if (r.below(3) == 0) one() else s, one(), one()))
        }.withIndex()) if (kind == "book") book("careless $i", w.first, w.second, w.third) else note("careless $i", w.first, w.second, w.third)
        for ((i, w) in ParityStir.documents("guide marks", marks).windowed(3).withIndex()) note("shaken $i", w[0].takeIf { i % 6 > 0 }, w[1], w[2])
        // Two edits of one document, as two devices make them: far more is merged than of three unlike ones.
        for ((kind, seeds) in listOf("book" to books, "marks" to marks)) for ((i, w) in ParityStir.made("two edits of a $kind") { _, r -> val s = seeds[r.below(seeds.size)]; listOf(Triple(s, ParityStir.document(r, s, 1 + r.below(3)), ParityStir.document(r, s, 1 + r.below(3)))) }.withIndex()) {
            if (kind == "book") book("edited twice $i", w.first, w.second, w.third) else note("edited twice $i", w.first, w.second, w.third)
        }
    }

    // ---- sync-items ----------------------------------------------------------------------------------------------------

    private fun prefs(text: String) = json.decodeFromString(NeuePreferences.serializer(), text)
    private fun written(p: NeuePreferences) = json.encodeToString(NeuePreferences.serializer(), p)
    private fun ui(text: String) = json.decodeFromString(UiPreferences.serializer(), text)
    private fun written(p: UiPreferences) = json.encodeToString(UiPreferences.serializer(), p)

    private fun items() = lane("sync-items", "SyncedPrefs, SyncPrefs' services and SyncedDeck") { a ->
        a.ask("which settings travel and which stay", "lists") {
            mapOf(
                "synced" to SyncedPrefs.SYNCED, "device" to SyncedPrefs.DEVICE, "aiSynced" to SyncedPrefs.AI_SYNCED, "aiDevice" to SyncedPrefs.AI_DEVICE, "format" to SyncedPrefs.FORMAT_SYNCED,
                "fields" to SyncedPrefs.fields, "aiFields" to SyncedPrefs.aiFields, "paths" to listOf(SyncedPrefs.PATH, SyncedPrefs.FORMAT_PATH), "services" to SyncPrefs.SERVICES,
                "each" to listOf(SyncPrefs.OFF, SyncPrefs.FOLDER, SyncPrefs.WEBDAV, SyncPrefs.GOOGLE_DRIVE),
            )
        }
        val connection = "{\"id\":\"c1\",\"provider\":\"custom\",\"label\":\"Local\",\"baseUrl\":\"http://127.0.0.1:1/v1\",\"model\":\"made-up\"}"
        val mine = listOf(
            "{}",
            "{\"theme\":\"INK\",\"scale\":1.25,\"poolWidth\":420.5,\"covers\":{\"d1\":[900000001,900000002]},\"arts\":{\"900000001\":-2},\"defaultDeckId\":\"d1\",\"deckZoom\":0.8,\"legalAsOf\":\"2026-01-05\",\"sync\":{\"service\":\"webdav\",\"webdavUrl\":\"https://cloud.test/\",\"webdavUser\":\"someone\"},\"ai\":{\"name\":\"Bo\",\"connections\":[$connection],\"active\":\"c1\",\"speechRate\":1.3,\"uses\":4}}",
            "{\"cardLists\":[{\"id\":\"l1\",\"name\":\"Hand traps\",\"ids\":[900000003]}],\"activeList\":\"l1\",\"genesys\":true,\"genesysCap\":150,\"operator\":{\"on\":true},\"ai\":{\"persona\":\"chessy\",\"chessyGifts\":{\"yarn\":3},\"heavySwarm\":true,\"panelWidth\":500.0}}",
        )
        for ((i, m) in mine.withIndex()) a.ask("what travels of the settings ${i + 1}", "extract", "prefs" to m) { SyncedPrefs.extract(prefs(m)).decodeToString() }
        fun apply(name: String, m: String, t: String) = a.ask(name, "apply", "prefs" to m, "synced" to t) { written(SyncedPrefs.apply(prefs(m), t.encodeToByteArray())) }
        val theirs = mine.map { SyncedPrefs.extract(prefs(it)).decodeToString() } + listOf(
            "{\"theme\":\"INK\"}", "{\"scale\":2.0,\"window\":{\"x\":1.0,\"y\":1.0,\"width\":900.0,\"height\":900.0},\"operator\":{\"on\":true},\"sync\":{\"service\":\"folder\"}}", "{\"ai\":{\"connections\":[$connection],\"active\":\"c1\",\"name\":\"Kit\",\"heavySwarm\":true}}",
            "{\"ai\":3,\"theme\":\"INK\"}", "{\"ai\":{}}", "{\"theme\":\"NOT_A_THEME\",\"foil\":\"none\"}", "{\"theme\":null}", "{\"later\":1,\"foil\":\" \",\"genesysCap\":99999}", "{\"covers\":{\"d\":[\" 7 \",\"7\",8,9,10,11]}}", "[]", "", "{\"defaultDeckId\":null}", "{\"legalAsOf\":\"yesterday\",\"contrast\":\"loud\"}",
        )
        for ((i, m) in mine.withIndex()) for ((j, t) in theirs.withIndex()) apply("settings ${i + 1} with what came ${j + 1}", m, t)
        for ((i, t) in ParityStir.documents("synced settings", theirs).withIndex()) apply("shaken settings $i", mine[i % mine.size], t)
        val chosen = "{\"look\":\"material\",\"defaultDeckId\":\"d1\",\"activeList\":\"l1\",\"poolList\":\"l1\"}"
        for ((i, t) in listOf(theirs[0], "{\"logo\":\"ai\"}", "{\"logo\":\"ai\",\"look\":\"later\"}", "{\"material\":{}}", "{\"cardLists\":[],\"activeList\":\"l2\"}", "{\"cardLists\":[],\"logo\":\"ai\",\"defaultDeckId\":null}").withIndex()) apply("what was chosen here, and cleared there ${i + 1}", chosen, t)
        a.ask("settings that are no text", "applyBytes", "prefs" to mine[1], "hex" to "7b2274686d6522ff") { written(SyncedPrefs.apply(prefs(mine[1]), ParityJson.unhex("7b2274686d6522ff"))) }
        val shared = listOf("{}", "{\"format\":\"OCG\",\"searchEffects\":false,\"searchColumns\":3}")
        for ((i, m) in shared.withIndex()) a.ask("what travels of the shared settings ${i + 1}", "extractFormat", "prefs" to m) { SyncedPrefs.extractFormat(ui(m)).decodeToString() }
        val formats = listOf("{\"format\":\"OCG\",\"searchEffects\":true}", "{\"searchColumns\":9,\"format\":\"OCG\"}", "{\"format\":\"GOAT\"}", "[]", "x", "{\"searchEffects\":\"false\"}", "{}")
        for ((i, m) in shared.withIndex()) for ((j, t) in (formats + ParityStir.documents("shared settings", formats)).withIndex()) a.ask("shared settings ${i + 1} with what came ${j + 1}", "applyFormat", "prefs" to m, "synced" to t) { written(SyncedPrefs.applyFormat(ui(m), t.encodeToByteArray())) }

        val deck = Deck(listOf(900000002, 900000001, 900000002).map(::CardId), listOf(CardId(900000003)), listOf(CardId(900000004)))
        for ((name, notes, extended) in listOf(Triple("Fox", "", null), Triple(" Fox \u00e9 \"two\" ", "Side in\nfor game 2", "{\"groups\":[1.50,1e2],\"siding\":{\"b\":null}}"), Triple("", "", "{}"))) {
            a.ask("a deck as it travels: ${name.trim()}", "deck", "name" to name, "main" to deck.main.map { it.value }, "extra" to deck.extra.map { it.value }, "side" to deck.side.map { it.value }, "notes" to notes, "extended" to extended) {
                outcome { SyncedDeck.of(StoredDeck(DeckEntry("d", name, deck, 5, 6, notes), extended?.let(::obj))).bytes().decodeToString() }
            }
        }
        val decks = listOf(
            "{\"name\":\"Fox\",\"main\":[900000001,900000002],\"extra\":[900000004],\"side\":[900000003],\"notes\":\"n\",\"extended\":{\"groups\":[{\"name\":\"Starters\"}],\"later\":1.50}}", "{\"name\":\"Fox\"}", "{\"main\":[1]}", "{\"name\":\"Fox\",\"main\":[\"1\",\" 2 \"]}", "{\"name\":\"Fox\",\"extended\":[]}", "{\"name\":\"Fox\",\"extended\":null,\"more\":{}}", "x",
        )
        for (t in decks + ParityStir.documents("synced decks", decks)) a.ask("a deck that came", "readDeck", "text" to t) {
            outcome { SyncedDeck.read(t.encodeToByteArray())?.let { listOf(it.bytes().decodeToString(), it.deck.main.map { c -> c.value }, it.deck.extra.map { c -> c.value }, it.deck.side.map { c -> c.value }) } }
        }
        val ids = listOf("decks/a.json", "decks/a/b.json", "decks/.json", "decks/ .json", "decks/a.jsonx", "deck/a.json", "decks/decks/.json", "decks/a.json.json", "")
        a.ask("a deck's id and its file", "ids", "of" to ids) { ids.map { listOf(SyncedDeck.idOf(it), SyncedDeck.path(it)) } }

    }
}
