package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.data.PoolCheck
import com.kaiharimoto.mastertool.core.data.PoolProgress
import com.kaiharimoto.mastertool.core.offline.ArtCount
import com.kaiharimoto.mastertool.core.offline.Offline
import com.kaiharimoto.mastertool.core.offline.WorkReadout
import com.kaiharimoto.mastertool.core.operator.Unattended
import com.kaiharimoto.mastertool.core.settings.SettingsCatalog
import com.kaiharimoto.mastertool.core.settings.SettingsFamily
import com.kaiharimoto.mastertool.core.settings.SettingsTopic
import com.kaiharimoto.mastertool.core.start.StartPrefs
import com.kaiharimoto.mastertool.core.start.StartState
import com.kaiharimoto.mastertool.core.start.StartStep
import com.kaiharimoto.mastertool.core.start.StartSteps
import com.kaiharimoto.mastertool.core.text.Dates
import com.kaiharimoto.mastertool.core.update.CpuArch
import com.kaiharimoto.mastertool.core.update.DesktopOs
import com.kaiharimoto.mastertool.core.update.NeueReleaseTrack
import com.kaiharimoto.mastertool.core.update.NeueUpdate
import com.kaiharimoto.mastertool.core.update.Release
import com.kaiharimoto.mastertool.core.update.ReleaseAsset
import com.kaiharimoto.mastertool.core.update.ReleaseNotesText
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.addJsonArray
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray

/**
 * Settings and what stands beside it (R7.1b): the page's index and its search (`settings-catalogue`), the setup offered on
 * opening (`start-steps`), what the pool and the art are said to be (`offline-words`), the release track (`release-track`),
 * a moment as it is read (`short-dates`) and whether the app closed as it started twice (`crash-loop`).
 */
internal object ParitySettings {
    fun lanes(): List<ParityLane> = listOf(catalogue(), startSteps(), offlineWords(), releaseTrack(), shortDates(), crashLoop())

    /** The three that read what somebody else wrote: a search, a version kept by another build, and GitHub's tags. */
    fun stirred(): List<ParityLane> = listOf(catalogue(), startSteps(), releaseTrack())

    private fun op(name: String, more: Map<String, JsonElement> = emptyMap()): JsonObject = JsonObject(mapOf("op" to JsonPrimitive(name)) + more)

    private fun bits(x: Float): String = java.lang.Integer.toHexString(x.toRawBits()).padStart(8, '0')

    private fun bits(x: Double): String = java.lang.Long.toHexString(x.toRawBits()).padStart(16, '0')

    // ---- settings-catalogue: core/settings/SettingsCatalog.kt ----

    /** Every other name a row or a topic answers to, so that one written wrong is asked for by itself. */
    private val aliases = """
        licenses attribution copyright acknowledgements instrument sans inter jetbrains mono ygoprodeck konami light dark material theme
        colour color paper ink animation moving ground rotate rotation orientation portrait landscape auto high contrast accessibility zoom
        interface size cards panes font lettering typeface larger smaller text scaling holographic card finish motion sensor tablet phone foil
        name style printed title banlist limited semi-limited forbidden numbers rail sidebar navigation pinned auto-hide idle immersive full
        screen fullscreen grid across effect keywords names decklist export picture image ai enable disable turn on off model provider api key
        credentials setup wizard claude chatgpt openai gemini openrouter local forget voice dictation tuning length context window video fact
        check effort reasoning level thinking transcript folded open hidden advisor connection review edit write modify changes permissions ask
        allow delete removal destructive confirm outward internet web network external ceiling read only no first persona chessy identity
        assistant rename personality sound meow purr record teach demonstration microphone transcription speech multilingual language audio
        recording retention everything memory markdown user notes computed evidence code learning insight duel playbook sleep cooling course
        study research crew crews deck draft unit gates standing stop start prevent system campaign autostart launch at login keep undo decisions
        history evaluations graded questions checker cost bill pricing charges credits tokens spending workers scouts advisors agent routing time
        budget merges distils recurring pause resume jobs pair paired phones device unpair close door follow world page editor typing speed run
        python scripts permission interpreter executable path python3 experiments trial results pairs permit harness lab trials limit cloud
        service account google drive sign in folder webdav shared icloud dropbox onedrive syncthing nextcloud owncloud pcloud koofr synology
        server identify sync now automatic by itself conflicts copies last weekly snapshots create backup snapshot save portable file recover
        rollback import from database update refresh download offline art images pictures hd preload readiness data artwork status host friends
        lobby password guests public url test address connectivity cloudflare tunnel installation token restart lan hosting wifi guest port
        nickname operator connector mcp background regenerate cli command remote domain access configure audit log recent activity publish website
        guide github pages branch target publishing credential secret site take down unpublish live published updates release install repeat
        onboarding revisit bug feedback logs trace crash diagnostic graphics renderer backend gpu android mobile layout touch ram performance
        storage files directory
    """.trimIndent().split(Regex("\\s+")).distinct()

    /** What a person types: names whole and half, two words that meet, a family's word beside a row's, and what is nothing. */
    private val typed = listOf(
        "", " ", "\t", "?!", "display", "Display", "DISPLAY", " display ", "disp", "displayed", "card", "cards", "card tr", "card names", "names card", "text size",
        "size text", "text", "t", "s", "a", "restore", "Restore", "rest", "back", "back up", "backup", "back up now", "backup now", "export backup", "site token", "token site",
        "operator token", "token", "guide token", "appearance", "appearance foil", "foil appearance", "building pool", "deck building", "assistant sleep", "sleep assistant",
        "app support", "app & support", "sharing", "sharing integrations port", "support licences", "data", "data offline", "high", "high contrast", "contrast high", "low contrast",
        "hi-res", "high resolution", "high-resolution art", "can friends reach it", "can friends reach it?", "seminar's", "keep a seminar's sound", "advisor's journal", "the", "the lounge",
        "lounge", "loun", "claude", "claude code", "claude at your desk", "zen", "zen itself", "itself", "limit", "limits", "limit on connection", "limit on", "on", "on this", "this",
        "python", "python run", "to run", "phone", "phone preview", "preview", "memory", "memory at rest", "rest memory", "what it knows", "it", "\u00e9", "f\u00f6il", "foil\u200b", "foil foil",
        "nothing here", "nothing", "zzz", "0", "3", "python3", "app", "neue", "name", "status", "status sync", "sync status", "sync by itself", "gui", "guides", "licence", "license", "licences", "licenses copyright",
        "your site", "site your", "drive", "google drive", "ice", "set", "setup", "setup wizard", "wizard setup connection", "look look", "motion ground", "pool columns auto", "columns grid cards",
    )

    private fun found(query: String, available: Set<SettingsTopic>) = buildJsonArray {
        SettingsCatalog.search(query, available).forEach { m -> add("${m.topic.name}|${m.label}|${m.row ?: "-"}") }
    }

    private fun catalogue(): ParityLane = ParityLane(
        "settings-catalogue", "com.kaiharimoto.mastertool.core.settings: SettingsFamily, SettingsTopic, SettingsCatalog (search, matchesRow)",
        buildList {
            add(ParityCase("the topics", op("topics"), buildJsonArray {
                SettingsTopic.entries.forEach { t -> addJsonArray { add(t.name); add(t.title); add(t.family.name); add(t.family.title) } }
            }))
            add(ParityCase("the families", op("families"), buildJsonArray { SettingsFamily.entries.forEach { add(it.title) } }))
            val all = SettingsTopic.entries.toSet()
            val desk = all - setOf(SettingsTopic.CONNECTIONS, SettingsTopic.PERMISSIONS, SettingsTopic.TEACHING, SettingsTopic.MEMORY)
            fun search(name: String, query: String, available: Set<SettingsTopic>) = add(
                ParityCase(name, op("search", mapOf("query" to JsonPrimitive(query), "without" to buildJsonArray { (all - available).forEach { add(it.name) } })), found(query, available)),
            )
            typed.forEach { search("typed '$it'", it, all) }
            aliases.forEach { search("the word $it", it, all) }
            // A word's half is a word too, and a word past its end is not.
            aliases.filter { it.length > 4 }.forEachIndexed { i, w -> if (i % 7 == 0) { search("half of $w", w.take(3), all); search("past $w", w + "q", all) } }
            ParityStir.texts("settings queries", typed + aliases, listOf(" ", "-", "'", "?", "&", "s", "on", "card", "sync", "up", "\u00e9", "\u0130", "\u200b")).forEachIndexed { i, q -> search("typed by nobody ${i + 1}", q, if (i % 3 == 0) desk else all) }
            listOf("card", "token", "sleep", "s", "chessy", "backup", "claude").forEach { search("with no Ai, $it", it, desk); search("nowhere, $it", it, emptySet()) }
            val rows = listOf(
                "Limit on connection" to "Limit on Home", "Limit on connection" to "Limit on ", "Limit on connection" to "Limit on", "Limit on connection" to "Limit on connection",
                "Advisor on connection" to "Advisor on Home", "Advisor on connection" to "Limit on Home", "Advisor on connection" to "advisor on Home",
                "Numbers from Ai's code" to "Numbers from Ai's code", "Numbers from Ai's code" to "Numbers from Rei's code", "Numbers from Ai's code" to "Numbers from Rei", "Numbers from Ai's code" to "Words from Rei's code",
                "Numbers from Ai's code" to "Numbers from 's code", "Look" to "Look", "Look" to "look", "Look" to "Looks", "Backups" to "Backups", "Back up now" to "Backups", "" to "",
            )
            rows.forEach { (indexed, shown) ->
                add(ParityCase("row $indexed for $shown", op("row", mapOf("indexed" to JsonPrimitive(indexed), "shown" to JsonPrimitive(shown))), JsonPrimitive(SettingsCatalog.matchesRow(indexed, shown))))
            }
        },
    )

    // ---- start-steps: core/start/StartSteps.kt ----

    private val states = listOf(
        "nothing" to StartState(false, false, true, false, false),
        "nothing ready" to StartState(false, false, true, false, false, false, false, false, false, false, false),
        "decks" to StartState(true, false, true, false, false, false, false, false, false, false, false),
        "sync on" to StartState(true, true, true, false, false, false, false, false, false, false, false),
        "ai off" to StartState(true, false, false, false, false, false, false, false, false, false, false),
        "ai connected" to StartState(true, false, true, true, false, false, false, false, false, false, false),
        "ai off and connected" to StartState(false, false, false, true, false, false, true, false, false, false, false),
        "art here" to StartState(true, false, true, false, true, false, false, false, false, false, false),
        "voice ready" to StartState(true, false, true, false, false, true, false, false, false, false, false),
        "world ready" to StartState(true, false, true, false, false, false, true, false, false, false, false),
        "rules chosen" to StartState(true, false, true, false, false, false, false, true, false, false, false),
        "record ready" to StartState(true, false, true, false, false, false, false, false, true, false, false),
        "lounge ready" to StartState(true, false, true, false, false, false, false, false, false, true, false),
        "seminar ready" to StartState(true, false, true, false, false, false, false, false, false, false, true),
        "everything" to StartState(true, true, true, true, true, true, true, true, true, true, true),
    )

    private fun state(s: StartState) = JsonPrimitive(
        listOf(s.hasDecks, s.syncOn, s.aiEnabled, s.aiConnected, s.artSettled, s.voiceReady, s.worldReady, s.rulesChosen, s.recordReady, s.loungeReady, s.seminarReady).joinToString("") { if (it) "1" else "0" },
    )

    private val typedVersions = listOf("neue-v1.0.0", "v1.0.43", " ", "\t", "dev", "0.0.0-dev", "1.2.24-beta.1", "1.2", "3ds-v1.0.0", "99999999999")

    /** What a version or a tag is read by. */
    private val versionWords = listOf("neue-v", "neue-rs-v", "v", "V", ".", "..", "-", "+", "0", "10", "2147483647", "2147483648", "-1", "beta.1", " ", "\u0661", "\u00a0", "3ds-v")

    private fun startSteps(): ParityLane = ParityLane(
        "start-steps", "com.kaiharimoto.mastertool.core.start: StartStep (its order, releases and of), StartState, StartSteps (pending, seen, isNew)",
        buildList {
            add(ParityCase("the steps", op("steps"), buildJsonArray {
                StartStep.entries.forEach { s -> addJsonArray { add(s.name); add(s.id); add(s.desk); add(s.apk); add(s.newOnly) } }
            }))
            listOf("look", "Look", "seminar", "ai", "", "zen").forEach { id -> add(ParityCase("of '$id'", op("of", mapOf("id" to JsonPrimitive(id))), JsonPrimitive(StartStep.of(id)?.name))) }
            add(ParityCase("a state left as it is", op("defaults"), state(StartState(false, false, false, false, false))))
            fun case(name: String, current: String, prefs: StartPrefs, s: StartState, android: Boolean) = add(
                ParityCase(
                    name,
                    op("pending", mapOf(
                        "current" to JsonPrimitive(current), "seen" to JsonPrimitive(prefs.seen), "done" to buildJsonArray { prefs.done.forEach { add(it) } },
                        "state" to state(s), "android" to JsonPrimitive(android),
                    )),
                    ParityJson.outcome {
                        buildJsonObject {
                            putJsonArray("steps") { StartSteps.pending(current, prefs, s, android).forEach { add(it.id) } }
                            put("new", StartSteps.isNew(prefs, s))
                        }
                    },
                ),
            )
            val desk = listOf("0.4.0", "1.0.0", "1.0.42", "1.0.43", "1.0.67", "1.0.68", "1.0.86", "1.0.87", "1.0.97", "1.1.7", "1.1.8", "1.1.13", "1.1.45", "1.2.14", "1.2.24", "2.0.0")
            val apk = listOf("1.3.0", "1.3.19", "1.3.20", "1.3.45", "1.3.64", "1.3.75", "1.3.86", "1.4.23", "1.4.76", "1.4.91", "1.5.0")
            states.forEach { (name, s) ->
                listOf("" to "never seen", "1.0.42" to "from an old one", "1.2.24" to "opened again", "9.0.0" to "gone back").forEach { (seen, how) ->
                    case("$name, $how", "1.2.24", StartPrefs(seen), s, false)
                    case("$name, $how, on a phone", "1.4.98", StartPrefs(seen), s, true)
                }
            }
            val bare = states[1].second
            val decks = states[2].second
            desk.forEach { v ->
                case("to $v", v, StartPrefs("1.0.0"), decks, false)
                case("since $v", "1.2.24", StartPrefs(v), decks, false)
                case("first at $v", v, StartPrefs(), decks, false)
            }
            apk.forEach { v ->
                case("to $v on a phone", v, StartPrefs("1.3.0"), decks, true)
                case("since $v on a phone", "1.4.98", StartPrefs(v), decks, true)
            }
            StartStep.entries.forEach { s ->
                case("new, but not ${s.id}", "1.2.24", StartPrefs("", listOf(s.id)), bare, false)
                case("old, but not ${s.id}", "1.2.24", StartPrefs("1.0.1", listOf(s.id, "gone")), decks, false)
            }
            fun seen(kept: String, current: String) = add(
                ParityCase("seen '$kept', opened as '$current'", op("seen", mapOf("kept" to JsonPrimitive(kept), "current" to JsonPrimitive(current))), JsonPrimitive(StartSteps.seen(kept, current))),
            )
            typedVersions.forEach { v -> seen(v, "1.2.24"); seen("1.0.0", v); seen(v, v) }
            listOf("1.2.24" to "1.2.9", "1.2.9" to "1.2.24", "1.2" to "1.2.0", "1.2.0" to "1.2", "1.2.0-beta" to "1.2.0", "1.2.0" to "1.2.0-beta").forEach { (kept, now) -> seen(kept, now) }
            // Versions as they are typed, and those that say nothing.
            ParityStir.texts("versions seen", desk + apk + typedVersions, versionWords).forEachIndexed { i, seen ->
                case("seen by nobody ${i + 1}", "1.2.24", StartPrefs(seen), if (i % 2 == 0) decks else bare, false)
                case("opening what nobody made ${i + 1}", seen, StartPrefs("1.0.0"), decks, i % 2 == 0)
            }
            typedVersions.forEach { seen ->
                case("seen '$seen'", "1.2.24", StartPrefs(seen), decks, false)
                case("seen '$seen' with nothing", "1.2.24", StartPrefs(seen), bare, false)
                case("opening '$seen'", seen, StartPrefs("1.0.0"), decks, false)
                case("opening '$seen' first", seen, StartPrefs(), bare, false)
            }
        },
    )

    // ---- offline-words: core/offline/Offline.kt ----

    private fun check(c: PoolCheck?): JsonElement = when (c) {
        null -> JsonNull
        is PoolCheck.Current -> buildJsonObject { put("is", "current"); put("version", c.version); put("cards", c.cards); put("at", c.checkedAt) }
        is PoolCheck.Behind -> buildJsonObject { put("is", "behind"); put("local", c.local); put("remote", c.remote); put("cards", c.cards); put("at", c.checkedAt) }
        is PoolCheck.Unreachable -> buildJsonObject { put("is", "unreachable"); put("cards", c.cards); put("at", c.checkedAt) }
    }

    private fun progress(p: PoolProgress?): JsonElement = when (p) {
        null -> JsonNull
        PoolProgress.Asking -> buildJsonObject { put("is", "asking") }
        is PoolProgress.Downloading -> buildJsonObject { put("is", "downloading"); put("bytes", p.bytes); put("expected", p.expected) }
        PoolProgress.Reading -> buildJsonObject { put("is", "reading") }
        is PoolProgress.Saving -> buildJsonObject { put("is", "saving"); put("done", p.done); put("total", p.total) }
    }

    private fun art(a: ArtCount?): JsonElement = if (a == null) JsonNull else buildJsonObject {
        put("have", a.have); put("unavailable", a.unavailable); put("total", a.total); put("bytes", a.bytes); put("perSecond", bits(a.perSecond))
    }

    private fun readout(r: WorkReadout?): JsonElement = if (r == null) JsonNull else buildJsonObject {
        put("label", r.label); put("figure", r.figure); put("fraction", r.fraction?.let(::bits)); put("detail", r.detail)
    }

    private fun offlineWords(): ParityLane = ParityLane(
        "offline-words", "com.kaiharimoto.mastertool.core.offline: ArtCount, Offline (poolLine, artLine, eta, readiness, readout), data.PoolCheck",
        buildList {
            val checks = listOf(
                "none" to null, "current" to PoolCheck.Current("147.20", 14_590, 5L), "current unknown" to PoolCheck.Current(null, 14_590, 5L),
                "behind" to PoolCheck.Behind("147.19", "147.20", 14_590, 5L), "behind, never written" to PoolCheck.Behind(null, "147.20", 14_590, 5L), "unreachable" to PoolCheck.Unreachable(14_590, 5L),
            )
            val updates = listOf(null, PoolProgress.Asking, PoolProgress.Downloading(4_200_000, 21_000_000), PoolProgress.Downloading(4_200_000, 0), PoolProgress.Reading, PoolProgress.Saving(500, 14_590))
            checks.forEach { (name, c) ->
                listOf(0, 1, 999, 14_590).forEach { cards ->
                    listOf(null, "12:04").forEach { clock ->
                        add(ParityCase("pool $name, $cards, ${clock ?: "no clock"}", op("pool", mapOf("check" to check(c), "cards" to JsonPrimitive(cards), "clock" to JsonPrimitive(clock), "updating" to JsonNull)), JsonPrimitive(Offline.poolLine(c, cards, clock, null))))
                    }
                }
            }
            updates.drop(1).forEachIndexed { i, p ->
                listOf(checks[0].second, checks[3].second).forEach { c ->
                    add(ParityCase("pool updating ${i + 1}${if (c == null) "" else ", behind"}", op("pool", mapOf("check" to check(c), "cards" to JsonPrimitive(3), "clock" to JsonPrimitive("12:04"), "updating" to progress(p))), JsonPrimitive(Offline.poolLine(c, 3, "12:04", p))))
                }
            }
            val counts = listOf(
                ArtCount.NONE, ArtCount(0, 0, 14_590, 0), ArtCount(6_210, 0, 14_590, 1_181_116_006, 11.5), ArtCount(6_000, 210, 14_590, 1_181_116_006, 0.0), ArtCount(14_589, 0, 14_590, 2_200_000_000, 3.0),
                ArtCount(14_580, 10, 14_590, 2_200_000_000, 3.0), ArtCount(14_600, 10, 14_590, 2_200_000_000), ArtCount(0, 14_590, 14_590, 0), ArtCount(1, 0, 3, 1_048_575, 0.01), ArtCount(2, 0, 3, 1_048_576, 100.0),
                ArtCount(-5, 0, 3, -1, 1.0), ArtCount(1, 0, -1, 7, 1.0), ArtCount(2147483647, 1, 2147483647, 1, 1.0), ArtCount(1_000, 0, 1_000_000, 5, 25.0), ArtCount(30_000_000, 0, 2_000_000_000, 5, 2.5),
            )
            counts.forEachIndexed { i, a ->
                add(ParityCase("art ${i + 1}", op("count", mapOf("art" to art(a))), buildJsonObject {
                    put("settled", a.settled); put("remaining", a.remaining); put("complete", a.complete); put("fraction", bits(a.fraction)); put("percent", a.percent)
                }))
                listOf(Triple(true, null, "on"), Triple(false, null, "off"), Triple(true, "No network", "on, a problem"), Triple(false, "No network", "off, a problem")).forEach { (on, problem, name) ->
                    add(ParityCase("art line ${i + 1}, $name", op("art", mapOf("art" to art(a), "on" to JsonPrimitive(on), "problem" to JsonPrimitive(problem))), JsonPrimitive(Offline.artLine(a, on, problem))))
                }
                add(ParityCase("art line ${i + 1}, turned off", op("art", mapOf("art" to art(a), "on" to JsonPrimitive(false), "problem" to JsonPrimitive("No network"), "switch" to JsonPrimitive(false))), JsonPrimitive(Offline.artLine(a, false, "No network", false))))
                listOf(null to "none", checks[1].second to "current", checks[3].second to "behind", checks[5].second to "unreachable").forEach { (c, name) ->
                    listOf(0, 14_590).forEach { cards ->
                        listOf(true, false).forEach { on ->
                            val r = Offline.readiness(c, cards, a, on)
                            add(ParityCase("ready ${i + 1}, $name, $cards, ${if (on) "on" else "off"}", op("ready", mapOf("check" to check(c), "cards" to JsonPrimitive(cards), "art" to art(a), "on" to JsonPrimitive(on))), buildJsonArray { add(r.ready); add(r.words) }))
                        }
                    }
                }
            }
            val waits = listOf(0 to 1.0, -1 to 1.0, 10 to 0.0, 10 to -1.0, 59 to 1.0, 60 to 1.0, 61 to 1.0, 119 to 2.0, 120 to 2.0, 5_340 to 1.0, 5_341 to 1.0, 5_400 to 1.0, 6_300 to 1.0, 6_301 to 1.0, 7_200 to 1.0, 8_100 to 1.0, 9_900 to 1.0, 14_590 to 0.5, 14_590 to 20.0, 1 to 0.001, 2147483647 to 0.0001, 10 to Double.NaN, 10 to Double.POSITIVE_INFINITY)
            waits.forEach { (left, speed) -> add(ParityCase("eta $left at $speed", op("eta", mapOf("left" to JsonPrimitive(left), "perSecond" to JsonPrimitive(bits(speed)))), JsonPrimitive(Offline.eta(left, speed)))) }
            (listOf<ArtCount?>(null) + counts).forEachIndexed { i, a ->
                listOf(true, false).forEach { running ->
                    listOf(null, "No network").forEach { problem ->
                        add(ParityCase("readout art $i, ${if (running) "running" else "still"}, ${problem ?: "well"}", op("readout", mapOf("pool" to JsonNull, "art" to art(a), "running" to JsonPrimitive(running), "problem" to JsonPrimitive(problem))), readout(Offline.readout(null, a, running, problem))))
                    }
                }
            }
            (updates.drop(1) + PoolProgress.Saving(14_590, 14_590) + PoolProgress.Downloading(1, 3)).forEachIndexed { i, p ->
                add(ParityCase("readout pool ${i + 1}", op("readout", mapOf("pool" to progress(p), "art" to art(counts[2]), "running" to JsonPrimitive(true), "problem" to JsonNull)), readout(Offline.readout(p, counts[2], true, null))))
            }
        },
    )

    // ---- release-track: core/update/NeueReleaseTrack.kt ----

    private fun asset(a: ReleaseAsset?): JsonElement = if (a == null) JsonNull else JsonPrimitive(a.name)

    private fun release(tag: String, vararg files: String, pre: Boolean = true, version: String = tag.removePrefix("v")) =
        Release(version, tag, "Notes of $tag", null, null, "page of $tag", pre, files.mapIndexed { i, f -> ReleaseAsset(f, "file $i", 10L + i) })

    private fun json(r: Release): JsonObject = buildJsonObject {
        put("version", r.versionName); put("tag", r.tagName); put("notes", r.notes); put("page", r.htmlUrl); put("pre", r.isPreRelease)
        putJsonArray("assets") { r.assets.forEach { add(it.name) } }
    }

    private fun update(u: NeueUpdate?): JsonElement = if (u == null) JsonNull else buildJsonArray { add(u.versionName); add(u.release.tagName); add(asset(u.installer)) }

    private val releaseNotes = listOf(
        "", " \n\n---\n", "Words alone.", "# Made up 1.2.3\n\n- **Windows:** `made-up.msi`. Installs for *your* user.\n- **Linux:** `made-up.deb`.\n\n---\n\n## Fixes\n\n**Decks**\n\n- *Undo* brings it back. (B1)\n  It keeps its colour.",
        "1. Close it.\n2. Open it.\n\n7) Seven\n8) Eight", "Words over\ntwo lines, 2 * 3 of them.\r\nA third.", "**Two** bold **runs**", "**The *Undo* of `groups`**", "*An `x` in **it***", "- [[Made-up Quill]] is named",
        "| Switch | Default |\n|---|---|\n| **Studies** | off |\n| `a` | *b* |", "> Said\n> twice\nand on", "```\nleft **as** it is\n\n  so\n```", "```cards\n3 Made-up Quill\n```\nAfter", "An unclosed **star and `tick", "### Three\n#Not one\n###### Six",
        "- one\n* two\n+ three\n\n- four",
    )

    private fun releaseTrack(): ParityLane = ParityLane(
        "release-track", "com.kaiharimoto.mastertool.core.update: DesktopOs, CpuArch, NeueReleaseTrack (versionOf, newest, installerFor, apkUpdate, installerName), ReleaseNotesText",
        buildList {
            listOf("Windows 11", "windows", "WINNT", "Darwin", "Mac OS X", "macOS", "Linux", "FreeBSD", "", "The Wind", "twin", "iMac").forEach { n -> add(ParityCase("system '$n'", op("os", mapOf("name" to JsonPrimitive(n))), JsonPrimitive(DesktopOs.of(n).name))) }
            listOf("aarch64", "AARCH64", "arm64", "x86_64", "amd64", "AMD64", "x64", "x86", "arm", "", "riscv64").forEach { n -> add(ParityCase("processor '$n'", op("arch", mapOf("name" to JsonPrimitive(n))), JsonPrimitive(CpuArch.of(n)?.name))) }
            val tags = listOf("neue-v1.2.3", " neue-v1.2.3 ", "neue-v", "neue-vx", "neue-v1", "v1.2.3", "1.2.3", "Neue-v1.2.3", "neue-rs-v0.3.0", "neue-v1.2.3-beta.1", "neue-v v1.2", "neue-vv1.2", "neue-v0", "3ds-v1.0.0", "", "neue-vneue-v1.2", "neue-v99999999999")
            val stirred = ParityStir.texts("release tags", tags, versionWords)
            (tags + (stirred - tags.toSet())).forEach { t ->
                add(ParityCase("tag '$t'", op("version", mapOf("tag" to JsonPrimitive(t))), ParityJson.outcome { JsonPrimitive(NeueReleaseTrack.versionOf(t)) }))
            }
            val files = arrayOf("neue-1.2.3.msi", "neue-1.2.3-arm64.dmg", "neue-1.2.3-x64.dmg", "neue-1.2.3.deb")
            val shelves = listOf(
                "all four" to files, "one image" to arrayOf("neue-1.0.9.dmg", "a.MSI"), "arm alone" to arrayOf("a-ARM64.DMG", "notes.txt"), "x64 and one more" to arrayOf("a-x64.dmg", "b.dmg"), "none" to emptyArray(),
                "nothing that opens" to arrayOf("a.zip", "msi", "dmg", "a.msi.sig"), "an app" to arrayOf("neue.apk", "other.apk"), "dots" to arrayOf(".msi", "-arm64.dmg", ".deb"),
            )
            shelves.forEach { (name, fs) ->
                val r = release("neue-v1.2.3", *fs)
                DesktopOs.entries.forEach { os ->
                    (listOf<CpuArch?>(null) + CpuArch.entries).forEach { a ->
                        add(ParityCase("installer of $name, ${os.name}, ${a?.name ?: "any"}", op("installer", mapOf("release" to json(r), "os" to JsonPrimitive(os.name), "arch" to JsonPrimitive(a?.name))), asset(NeueReleaseTrack.installerFor(r, os, a))))
                    }
                }
            }
            val lists = listOf(
                "none" to emptyList(),
                "one newer" to listOf(release("neue-v1.2.4", *files)),
                "in no order" to listOf(release("neue-v1.2.9", *files), release("neue-v1.2.10", "b.msi"), release("v1.4.98", "c.apk", pre = false), release("neue-v1.2.4", *files)),
                "the same twice" to listOf(release("neue-v1.3.0", "first.msi"), release("neue-v1.3", "second.msi"), release("neue-v1.3.0", "third.msi")),
                "other tracks" to listOf(release("v9.9.9", "c.apk", pre = false), release("neue-rs-v9.9.9", "r.msi"), release("3ds-v9.9.9", "d.3dsx")),
                "a beta" to listOf(release("neue-v1.3.0-beta.1", "b.msi"), release("neue-v1.2.24", "a.msi")),
                "not a pre-release" to listOf(release("neue-v2.0.0", "a.msi", pre = false)),
                "a number too long" to listOf(release("neue-v2.0.0", "a.msi"), release("neue-v99999999999", "b.msi")),
                "tags with nothing" to listOf(release("neue-v"), release("neue-vnext"), release("", "a.msi")),
            )
            lists.forEach { (name, rs) ->
                listOf("1.2.3", "1.2.24", "1.3.0", "0.0.0-dev", "", "dev").forEach { now ->
                    add(ParityCase("newest of $name over '$now'", op("newest", mapOf("releases" to buildJsonArray { rs.forEach { add(json(it)) } }, "current" to JsonPrimitive(now), "os" to JsonPrimitive("WINDOWS"), "arch" to JsonNull)), ParityJson.outcome { update(NeueReleaseTrack.newest(rs, now, DesktopOs.WINDOWS)) }))
                }
                add(ParityCase("newest of $name for a Mac", op("newest", mapOf("releases" to buildJsonArray { rs.forEach { add(json(it)) } }, "current" to JsonPrimitive("1.0.0"), "os" to JsonPrimitive("MAC"), "arch" to JsonPrimitive("X64"))), ParityJson.outcome { update(NeueReleaseTrack.newest(rs, "1.0.0", DesktopOs.MAC, CpuArch.X64)) }))
            }
            stirred.chunked(4).forEachIndexed { i, ts ->
                val rs = ts.map { release(it, *files) } + release("neue-v1.2.4", "a.msi")
                add(ParityCase("newest of nobody's ${i + 1}", op("newest", mapOf("releases" to buildJsonArray { rs.forEach { add(json(it)) } }, "current" to JsonPrimitive("1.2.3"), "os" to JsonPrimitive("LINUX"), "arch" to JsonNull)), ParityJson.outcome { update(NeueReleaseTrack.newest(rs, "1.2.3", DesktopOs.LINUX)) }))
            }
            val apks = listOf(
                "none" to null, "newer" to release("v1.4.98", "notes.txt", "kai.apk", "two.apk", pre = false), "a pre-release" to release("v1.4.98", "kai.apk"), "no app" to release("v1.4.98", "a.zip", pre = false),
                "a number too long" to release("v99999999999", "kai.apk", pre = false), "older" to release("v1.4.0", "kai.apk", pre = false), "loud" to release("v1.4.98", "KAI.APK", pre = false),
            )
            apks.forEach { (name, r) ->
                listOf("1.4.97", "1.4.98", "dev", "").forEach { now ->
                    add(ParityCase("a phone's update, $name over '$now'", op("apk", mapOf("release" to (r?.let(::json) ?: JsonNull), "current" to JsonPrimitive(now))), ParityJson.outcome { update(NeueReleaseTrack.apkUpdate(r, now)) }))
                }
            }
            // What the update window says of a release's notes (B1086).
            releaseNotes.forEachIndexed { i, notes ->
                add(ParityCase("notes ${i + 1}", op("notes", mapOf("notes" to JsonPrimitive(notes))), buildJsonArray { ReleaseNotesText.lines(notes).forEach { add(buildJsonArray { add(it.text); add(it.heading) }) } }))
            }
            // In its pieces: whole, it begins as the app's own data folder is named, which no fixture may hold.
            DesktopOs.entries.forEach { os -> (listOf<CpuArch?>(null) + CpuArch.entries).forEach { a -> add(ParityCase("a name for ${os.name}, ${a?.name ?: "any"}", op("name", mapOf("version" to JsonPrimitive("1.2.3"), "os" to JsonPrimitive(os.name), "arch" to JsonPrimitive(a?.name))), buildJsonArray { NeueReleaseTrack.installerName("1.2.3", os, a).split("-").forEach { add(it) } })) } }
        },
    )

    // ---- short-dates: core/text/Dates.kt ----

    private fun shortDates(): ParityLane = ParityLane(
        "short-dates", "com.kaiharimoto.mastertool.core.text.Dates.short",
        buildList {
            val moments = listOf(
                0L, 59_999L, 60_000L, 86_399_999L, 86_400_000L, -1L, -86_400_000L, 1_759_535_160_000L, 1_767_225_599_999L, 1_767_225_600_000L, 1_798_761_600_000L, 1_709_164_800_000L, 1_709_251_199_000L, 951_782_400_000L, -62_135_596_800_000L,
                1_733_011_200_000L, 1_738_368_000_000L, 1_740_787_200_000L, 1_743_465_600_000L, 1_746_057_600_000L, 1_748_736_000_000L, 1_751_328_000_000L, 1_754_006_400_000L, 1_756_684_800_000L, 1_761_955_200_000L,
            )
            moments.forEach { at ->
                listOf(0, 60, -300, 330, 840, -720).forEach { offset ->
                    val nows = listOf(null, at, at + 86_400_000L * 200)
                    nows.forEachIndexed { i, now ->
                        add(ParityCase("$at at $offset, ${listOf("no year", "this year", "later")[i]}", buildJsonObject { put("at", at); put("offset", offset); put("now", now) }, JsonPrimitive(Dates.short(at, offset, now))))
                    }
                }
            }
        },
    )

    // ---- crash-loop: core/operator/Unattended.kt ----

    private fun crashLoop(): ParityLane = ParityLane(
        "crash-loop", "com.kaiharimoto.mastertool.core.operator.Unattended: crashLoop, AT_START_MS",
        buildList {
            val at = Unattended.AT_START_MS
            val runs = listOf(
                "none" to emptyList(), "one" to listOf(100L to 200L), "two at start" to listOf(100L to 200L, 1_000_000L to 1_000_005L), "two, out of order" to listOf(1_000_000L to 1_000_005L, 100L to 200L),
                "one long run" to listOf(100L to 100L + at + 1, 1_000_000L to 1_000_005L), "the newest long" to listOf(100L to 200L, 1_000_000L to 1_000_001L + at), "just at the edge" to listOf(100L to 100L + at, 1_000_000L to 1_000_000L + at),
                "one run twice" to listOf(1_000_000L to 1_000_005L, 1_000_000L to 1_000_009L), "a run that failed late too" to listOf(100L to 200L, 1_000_000L to 9_000_000L, 1_000_000L to 1_000_005L),
                "three, the first long" to listOf(1L to 9_999_999L, 100L to 200L, 1_000_000L to 1_000_005L), "a crash before its start" to listOf(100L to 99L, 1_000_000L to 1_000_005L), "at once" to listOf(100L to 100L, 1_000_000L to 1_000_000L),
            )
            runs.forEach { (name, rs) ->
                listOf(null, 1_000_000L, 100L, 5L).forEach { previous ->
                    add(ParityCase("$name, before ${previous ?: "nothing"}", buildJsonObject { putJsonArray("runs") { rs.forEach { (s, c) -> addJsonArray { add(s); add(c) } } }; put("previous", previous) }, JsonPrimitive(Unattended.crashLoop(rs, previous))))
                }
            }
        },
    )
}
