package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.BlindWork
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.providers.ConnectKind
import com.kaiharimoto.mastertool.core.ai.providers.ModelNames
import com.kaiharimoto.mastertool.core.ai.providers.Prices
import com.kaiharimoto.mastertool.core.ai.providers.Provider
import com.kaiharimoto.mastertool.core.ai.providers.Providers
import com.kaiharimoto.mastertool.core.ai.providers.SavedConnections
import com.kaiharimoto.mastertool.core.ai.providers.SetupGuide
import com.kaiharimoto.mastertool.core.ai.providers.SetupStep
import com.kaiharimoto.mastertool.core.ai.providers.SetupSteps
import com.kaiharimoto.mastertool.core.ai.wire.AnthropicModels
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.update.DesktopOs
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R6.1b, `ai-providers`: every way to reach a model (`Providers`), a model's id as a person says it (`ModelNames`), the
 * prices not asked by `ai-trace` (a connection's host, the estimates, the words), what setup reuses of the connections
 * made (`SavedConnections`, never a key), the wizard's steps and words (`SetupSteps`, `SetupGuide`) and `BlindWork`.
 *
 * The providers' own words and addresses are held by their SHA-256 and length, not as text: one of them names a
 * person in a header. Real model ids come only from Kotlin's own fixed tables: the providers' preferred and preset
 * models, `AnthropicModels.DEFAULT`, and the price tables of `DeepSeek` and Grok, read off `Prices` itself; every
 * other id, address, key and connection is made up.
 */
internal object ParityAiProviders {
    fun lanes(): List<ParityLane> = listOf(providers())

    private fun strs(xs: Iterable<String>): JsonArray = buildJsonArray { xs.forEach { add(JsonPrimitive(it)) } }

    private fun opt(x: String?): JsonElement = x?.let { JsonPrimitive(it) } ?: JsonNull

    private fun digest(text: String?): JsonElement = text?.let {
        buildJsonObject { put("sha256", ParityJson.sha256(it.encodeToByteArray())); put("units", it.length) }
    } ?: JsonNull

    private fun provider(p: Provider): JsonObject = buildJsonObject {
        put("id", p.id); put("label", p.label); put("kind", p.kind.name); put("wire", p.wire.name); put("blurb", digest(p.blurb))
        put("baseUrl", digest(p.baseUrl)); put("keyPage", digest(p.keyPage)); put("envVars", strs(p.envVars)); put("keyPrefix", opt(p.keyPrefix))
        put("needsKey", p.needsKey); put("prefer", strs(p.prefer)); put("presetModels", strs(p.presetModels)); put("efforts", strs(p.efforts))
        put("defaultEffort", p.defaultEffort); put("desktopOnly", p.desktopOnly); put("program", opt(p.program)); put("caution", digest(p.caution))
        put("headers", buildJsonArray { p.headers.forEach { (k, v) -> add(buildJsonArray { add(JsonPrimitive(k)); add(digest(v)) }) } })
        put("sendsEffort", p.sendsEffort); put("docs", digest(p.docs))
    }

    @Suppress("UNCHECKED_CAST")
    private fun table(name: String): Map<String, Prices.Price> =
        Prices::class.java.getDeclaredField(name).also { it.isAccessible = true }.get(Prices) as Map<String, Prices.Price>

    private fun price(p: Prices.Price?): JsonElement = p?.let {
        buildJsonObject {
            put("input", ParityJson.double(it.input)); put("output", ParityJson.double(it.output)); put("cacheRead", ParityJson.double(it.cacheRead))
            put("cacheWrite", ParityJson.double(it.cacheWrite)); put("above", it.above?.let { a -> JsonPrimitive(a) } ?: JsonNull); put("beyond", price(it.beyond))
        }
    } ?: JsonNull

    private val urls = listOf(
        "https://api.example.com/v1", "HTTPS://Api.Example.com/v1/", "http://localhost:11434/v1", "http://127.0.0.1:8000", "http://127.5.5.5/v1",
        "http://192.168.1.20:1234/v1", "http://10.0.0.5/v1", "http://172.16.0.1/v1", "http://172.32.0.1/v1", "http://100.64.1.1/v1", "http://100.128.0.1/v1",
        "http://169.254.0.1/v1", "http://169.254.7.9/v1", "http://192.168.1.1.example.com/v1", "http://8.8.8.8/v1", "http://api.example.com/v1", "http://box.local:8080/v1", "http://box.lan/v1", "http://box.home.arpa/v1",
        "http://[::1]:8080/v1", "http://[::1]/v1", "http://::1/v1", "http://LOCALHOST/v1", "  http://localhost/v1  ", "ftp://x", "", "   ", "https://",
        "http://", "http:///v1", "http://192.168.1/v1", "http://192.168.1.1.5/v1", "http://\u0661\u0669\u0662.\u0661\u0666\u0668.\u0661.\u0661/v1",
        "http://0192.168.1.1/v1", "http://192.168.-1.1/v1", "example.com", "https://[fe80::1]/v1", "http://[127.0.0.1]/v1", "localhost:8000",
        "http://localhost@8.8.8.8/v1", "http://localhost:1@8.8.8.8/v1", "http://a@10.0.0.1/v1", "http://example.com?.local", "http://example.com#.lan", "http://example.com\\.local/v1",
        "http://10.1.1.1.example.com/v1", "http://010.0.0.1/v1", "http://10.0.0.256/v1", "http://10.0.0.255/v1", "http://example.com%2f.local/v1", "http://127.example.com/v1",
        "http://10.0.0.1?x", "http://10.0.0.1#x", "http://10.0.0.1 .example.com/v1", "http://10.0.0./v1", "http://1000.0.0.1/v1", "http://[::1", "http://[::1]x.example/v1", "http://[::1]:x/v1", "http://[::1]:", "http://box.local\u0001/v1",
    )

    private fun providers(): ParityLane {
        val cases = ArrayList<ParityCase>()
        cases += ParityCase("the providers", buildJsonObject { put("op", "providers") }, buildJsonObject {
            put("all", buildJsonArray { Providers.all.forEach { add(provider(it)) } })
            put("efforts", strs(Providers.EFFORTS))
            put("presets", buildJsonArray { Providers.compatiblePresets.forEach { p -> add(buildJsonArray { add(JsonPrimitive(p.name)); add(digest(p.baseUrl)); add(digest(p.keyPage)) }) } })
            put("kinds", buildJsonArray { ConnectKind.entries.forEach { k -> add(buildJsonArray { add(JsonPrimitive(k.name)); add(JsonPrimitive(k.title)); add(JsonPrimitive(k.line)) }) } })
        })
        cases += ParityCase("by kind, by id and where", buildJsonObject { put("op", "lookups") }, buildJsonObject {
            put("of", buildJsonArray { ConnectKind.entries.forEach { k -> add(strs(Providers.of(k).map { it.id })) } })
            put("byId", buildJsonArray { (Providers.all.map { it.id } + listOf("made-up", "", "Anthropic")).forEach { add(opt(Providers.byId(it)?.id)) } })
            put("byIdNull", opt(Providers.byId(null)?.id))
            put("per", buildJsonArray {
                Providers.all.forEach { p ->
                    add(buildJsonObject {
                        put("typed", Providers.typedAddress(p))
                        put("available", buildJsonArray { DesktopOs.entries.forEach { add(JsonPrimitive(Providers.available(p, it))) } })
                        put("install", buildJsonArray { DesktopOs.entries.forEach { add(strs(Providers.install(p, it))) } })
                        put("login", opt(Providers.login(p)))
                        put("starting", strs(listOf(Providers.startingAddress(p, false), Providers.startingAddress(p, true))))
                        put("phone", Providers.examplePhoneAddress(p))
                    })
                }
            })
        })
        for (u in urls) {
            cases += ParityCase("address \"$u\"", buildJsonObject { put("op", "address"); put("url", u) }, buildJsonObject {
                put("plain", Providers.plainHttpAllowed(u)); put("device", Providers.isThisDevice(u)); put("problem", opt(Providers.addressProblem(u)))
                put("saved", SavedConnections.address(u))
            })
        }
        cases += ParityCase("address null", buildJsonObject { put("op", "addressNull") }, JsonPrimitive(SavedConnections.address(null)))
        val keys = listOf("", "  ", "sk-ant-abc", "sk-proj-abc", "sk-or-x", "AIza-made-up", "sk-ant a", "sk-ant-\u00a0x", "sk-ant-\u2003x", " sk-ant-pad ", "\u0085sk-ant-x")
        cases += ParityCase("keys", buildJsonObject { put("op", "keys"); put("keys", strs(keys)) }, buildJsonArray {
            Providers.all.forEach { p -> add(buildJsonArray { keys.forEach { k -> add(opt(Providers.keyProblem(p, k))) } }) }
        })
        // The models offered and the one recommended, from the providers' own lists and made-up ids.
        val own = (Providers.all.flatMap { it.prefer + it.presetModels } + AnthropicModels.DEFAULT).filter { it.isNotEmpty() }.distinct()
        val lists = listOf(
            own, own.reversed(), own.map { "$it-preview" } + own.map { "$it-exp" } + own, own.map { it.uppercase() },
            listOf("model-a", "text-embedding-a", "model-b-tts", "image-model", "MODEL-A", "model-a", "realtime-x", "a-search-preview-b", "whisper-z", "made-up-davinci", "made-up-babbage"),
            emptyList(),
            own.map { "$it-live-preview" } + own.map { "$it-LIVE-001" } + "olive-7b" + own,
            listOf("aqa", "veo-3", "paper-lamp", "gemini-9-robotics-er", "GPT-9", "gemini-9-pro", "claude-lamp", "x/openai/y"),
            listOf("aqa", "paper-lamp", "sora-9", "lyria-2", "made-up-computer-use"),
        )
        for ((i, l) in lists.withIndex()) {
            cases += ParityCase("models $i", buildJsonObject { put("op", "models"); put("list", strs(l)) }, buildJsonObject {
                put("chat", strs(Providers.chatModels(l)))
                put("recommended", buildJsonArray { Providers.all.forEach { add(opt(Providers.recommended(it, l))) } })
            })
        }
        // A model's id as a person says it: the providers' own ids, and the same with a route, a date and a version.
        val ids = own + own.flatMap { listOf("us.anthropic.$it-20250101-v1:0", "models/$it", "$it-latest", "$it@20250101", "$it-2025-01-01", "$it-001", "openai/$it") } +
            listOf("", "  ", "claude", "claude-2.1", "claude-3-5-made-up", "gpt-", "gpt-a-b-c", "o1", "o9-made", "made-up_model:7b", "Model A", "x/claude-made-up-9", "\u00dfmodel")
        cases += ParityCase("model names", buildJsonObject { put("op", "names"); put("ids", strs(ids)) }, buildJsonObject {
            put("short", strs(ids.map { ModelNames.short(it) }))
            put("served", strs(ids.map { ModelNames.served(it) }))
            put("label", buildJsonArray { for (p in listOf("", "claude-code", "anthropic")) add(strs(ids.map { ModelNames.label(it, p) })) })
            put("shortLabel", buildJsonArray { for (p in listOf("", "claude-code", "openai")) add(strs(ids.map { ModelNames.shortLabel(it, p) })) })
        })
        cases += ParityCase("model words", buildJsonObject { put("op", "modelWords") }, buildJsonObject {
            put("defaultMeans", strs((Providers.all.map { it.id } + "made-up").map { ModelNames.defaultMeans(it) }))
            put("note", buildJsonArray { (Providers.all.map { it.id } + "").forEach { add(opt(ModelNames.note(it))) } })
        })
        // Prices on a connection's host, from the tables Kotlin keeps for them.
        val deepseek = table("deepseek").keys.toList()
        val grok = table("grok").keys.toList()
        val hosts = listOf("https://api.deepseek.com/v1", "https://api.x.ai/v1", "https://api.example.com/v1", null)
        val models = deepseek + grok + grok.map { it + "made-up" } + deepseek.map { "  Routed/" + it.uppercase() } + listOf("made-up", "")
        for (h in hosts) {
            for (provider in listOf("compatible", "anthropic", "openai")) {
                cases += ParityCase("price on $provider at $h", buildJsonObject { put("op", "price"); put("provider", provider); put("host", opt(h)); put("models", strs(models)) },
                    buildJsonArray { models.forEach { m -> add(price(Prices.of(AiConnection("c", provider, baseUrl = h, model = m)))) } })
            }
        }
        val usages = listOf(Usage(1000, 500), Usage(100_000, 10, cacheRead = 100_000), Usage(0, 0), Usage(150_000, 1, cacheWrite = 60_000))
        val asked = (deepseek + grok).map { Prices.of(AiConnection("c", "compatible", baseUrl = if (it.startsWith("deepseek")) hosts[0] else hosts[1], model = it)) }
        cases += ParityCase("costs", buildJsonObject { put("op", "costs") }, buildJsonObject {
            put("cost", buildJsonArray { asked.forEach { p -> add(buildJsonArray { usages.forEach { u -> add(ParityJson.double(Prices.cost(p!!, u))) } }) } })
            put("assumed", buildJsonArray { listOf(0L, 1L, 5L, 10L, 15L, 25L, 1_000_001L, -10L).forEach { t -> val u = Prices.assumed(t); add(buildJsonArray { add(JsonPrimitive(u.input)); add(JsonPrimitive(u.output)) }) } })
            put("estimate", buildJsonArray { asked.forEach { p -> add(ParityJson.double(Prices.estimate(p!!, 2_000_000))) } })
            put("words", strs(listOf(null, 0.0, 0.004, 0.019, 1.8, 24.0, 123.456, 1_234_567.8).map { Prices.words(it) }))
            put("total", buildJsonArray {
                add(opt(Prices.total(emptyList())?.toString()))
                add(Prices.total(asked.zip(usages + usages + usages).take(3))?.let { ParityJson.double(it) } ?: JsonNull)
                add(Prices.total(listOf(null to usages[0], asked[0] to usages[1]))?.let { ParityJson.double(it) } ?: JsonNull)
            })
            put("constants", strs(listOf(Prices.UNKNOWN, Prices.AS_OF))); put("share", ParityJson.double(Prices.ESTIMATE_READ_SHARE))
        })
        savedConnections(cases)
        setup(cases)
        cases += ParityCase("blind work", buildJsonObject { put("op", "blind") }, buildJsonObject {
            put("refusal", buildJsonArray { (Providers.all.map { it.id } + listOf("made-up")).forEach { add(opt(BlindWork.refusal(it, "The exam"))) }; add(opt(BlindWork.refusal(null, "x"))) })
            put("pin", buildJsonArray {
                listOf(listOf("c1", "m1", "c1", "m1", "anthropic"), listOf("c1", "m1", "c2", "m1", "anthropic"), listOf("c1", "m1", "c1", "m2", "openai"),
                    listOf("c1", "m1", "c1", "m1", "codex"), listOf("c1", "m1", null, null, null)).forEach { a ->
                    add(opt(BlindWork.pinRefusal(a[0]!!, a[1]!!, a[2], a[3], a[4], "Sleep")))
                }
            })
        })
        return ParityLane("ai-providers", "com.kaiharimoto.mastertool.core.ai.providers.*, BlindWork", cases)
    }

    private fun savedConnections(cases: MutableList<ParityCase>) {
        fun c(id: String, provider: String, base: String? = null, label: String = "", model: String = "") = AiConnection(id, provider, label = label, model = model, baseUrl = base)
        val saved = listOf(
            c("a", "compatible", "https://api.example.com/v1/", "Mine"), c("b", "compatible", "HTTPS://API.EXAMPLE.COM/v1", " mine ", "model-a"),
            c("c", "compatible", "https://other.example.com/v1", "Other"), c("d", "compatible", "  ", "Blank"), c("e", "compatible", null, "None"),
            c("f", "anthropic", null, "", "model-a"), c("g", "anthropic", "https://ignored.example.com", "", "model-b"), c("h", "ollama", "http://localhost:11434/v1"),
            c("i", "made-up", "https://x.example.com"), c("j", "compatible", "https://api.example.com/V1", "Mine"),
            c("k", "compatible", "https://api.example.com/v1", "Second"),
        )
        val withKeys = setOf("a", "c", "f", "h", "j", "k")
        cases += ParityCase("saved connections", buildJsonObject { put("op", "saved") }, buildJsonObject {
            put("presets", strs(SavedConnections.presets(saved).map { it.id }))
            val asks = listOf(
                "compatible" to "https://api.example.com/v1", "compatible" to "https://API.example.com/v1/", "compatible" to "https://api.example.com/V1",
                "anthropic" to null, "anthropic" to "https://somewhere.example.com", "ollama" to "http://localhost:11434/v1", "ollama" to "http://LOCALHOST:11434/v1",
                "made-up" to "https://x.example.com", "made-up" to null, "compatible" to null,
            )
            put("same", buildJsonArray { asks.forEach { (p, b) -> add(strs(saved.filter { SavedConnections.sameService(it, p, b) }.map { it.id })) } })
            put("keyFrom", buildJsonArray { asks.forEach { (p, b) -> add(opt(SavedConnections.keyFrom(saved, p, b) { it.id in withKeys }?.id)) } })
            put("replaced", buildJsonArray {
                listOf(c("n1", "compatible", "https://api.example.com/v1", "MINE"), c("n2", "compatible", "https://api.example.com/v1", "Mine", "model-a"),
                    c("n3", "anthropic", null, "", "model-b"), c("n4", "anthropic", null, "x", "model-a"), c("n5", "compatible", "https://new.example.com/v1", "Mine"))
                    .forEach { add(opt(SavedConnections.replaced(saved, it)?.id)) }
            })
        })
    }

    private fun setup(cases: MutableList<ParityCase>) {
        val providers = Providers.all + listOf<Provider?>(null)
        cases += ParityCase("setup steps", buildJsonObject { put("op", "steps") }, buildJsonObject {
            put("steps", buildJsonArray { SetupStep.entries.forEach { s -> add(buildJsonArray { add(JsonPrimitive(s.name)); add(JsonPrimitive(s.title)); add(JsonPrimitive(s.short)) }) } })
            put("per", buildJsonArray {
                providers.forEach { p ->
                    add(buildJsonObject {
                        put("of", strs(SetupSteps.of(p).map { it.name }))
                        put("next", buildJsonArray { SetupStep.entries.forEach { add(opt(SetupSteps.next(it, p)?.name)) } })
                        put("back", buildJsonArray { SetupStep.entries.forEach { add(opt(SetupSteps.back(it, p)?.name)) } })
                        put("position", buildJsonArray { SetupStep.entries.forEach { val (a, b) = SetupSteps.position(it, p); add(buildJsonArray { add(JsonPrimitive(a)); add(JsonPrimitive(b)) }) } })
                    })
                }
            })
        })
        cases += ParityCase("setup guide", buildJsonObject { put("op", "guide") }, buildJsonObject {
            put("choosing", strs(SetupGuide.choosing))
            put("needs", buildJsonArray {
                for (k in ConnectKind.entries + listOf<ConnectKind?>(null)) for (p in providers) for (d in listOf(false, true)) add(strs(SetupGuide.needs(k, p, d)))
            })
            put("trouble", buildJsonArray {
                for (s in SetupStep.entries) for (p in providers) for (d in listOf(false, true)) {
                    add(buildJsonArray { SetupGuide.trouble(s, p, d).forEach { t -> add(buildJsonArray { add(JsonPrimitive(t.problem)); add(JsonPrimitive(t.fix)) }) } })
                }
            })
        })
    }
}
