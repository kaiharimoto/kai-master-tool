package com.kaiharimoto.neue.ai

import com.anthropic.client.AnthropicClient
import com.anthropic.core.RequestOptions
import com.anthropic.core.http.Headers
import com.anthropic.core.http.HttpClient
import com.anthropic.core.http.HttpRequest
import com.anthropic.core.http.HttpResponse
import com.anthropic.errors.AnthropicIoException
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.runBlocking
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.InputStream
import java.util.concurrent.CompletableFuture

/**
 * Neue's own Anthropic backend with nothing behind it: the library writes its request into memory and reads recorded text
 * for the answer, so no socket is opened and no address is asked. What the parity lanes `anthropic-request` and
 * `anthropic-stream` ask.
 */
internal class MadeUpAnthropic(key: String = KEY, baseUrl: String? = null) {
    /** What the library would have sent. */
    class Sent(val method: String, val url: String, val headers: Map<String, List<String>>, val body: String)

    /** What it is answered: a status and its text, broken off with an [IOException] of these words when [cut] is said. */
    class Recorded(val status: Int = 200, val text: String = "", val cut: String? = null, val refused: String? = null)

    val sent = mutableListOf<Sent>()
    private val answers = ArrayDeque<Recorded>()
    val backend = AnthropicBackend(key, baseUrl, now = { AT })

    private val memory = object : HttpClient {
        override fun execute(request: HttpRequest, requestOptions: RequestOptions): HttpResponse {
            val out = ByteArrayOutputStream()
            request.body?.writeTo(out)
            sent += Sent(request.method.name, request.url(), request.headers.names().associate { it.lowercase() to request.headers.values(it) }, out.toString(Charsets.UTF_8))
            val answer = answers.removeFirst()
            // What the library's own client makes of a request that never got through (`OkHttpClient.kt`).
            answer.refused?.let { throw AnthropicIoException("Request failed", IOException(it)) }
            return object : HttpResponse {
                private val stream: InputStream = answer.stream()
                override fun statusCode() = answer.status
                override fun headers(): Headers = Headers.builder().build()
                override fun body() = stream
                override fun close() = stream.close()
            }
        }

        override fun executeAsync(request: HttpRequest, requestOptions: RequestOptions): CompletableFuture<HttpResponse> = error("not asked")
        override fun close() = Unit
    }

    init {
        // The library's own options stay (the address, the key, no second try); only what carries the request is changed.
        val field = AnthropicBackend::class.java.getDeclaredField("client").apply { isAccessible = true }
        val real = field.get(backend) as AnthropicClient
        field.set(backend, real.withOptions { it.httpClient(memory) })
        real.close()
    }

    /** One turn, answered with [recorded]: every event it reports. */
    fun turn(request: TurnRequest, recorded: Recorded): List<BackendEvent> {
        answers += recorded
        return runBlocking { backend.turn(request).toList() }
    }

    /** The models, a page an answer. */
    fun models(pages: List<Recorded>): Result<List<String>> {
        answers += pages
        return runBlocking { backend.models() }.also { answers.clear() }
    }

    private fun Recorded.stream(): InputStream {
        val whole = ByteArrayInputStream(text.toByteArray())
        val end = cut ?: return whole
        return object : InputStream() {
            override fun read(): Int = whole.read().also { if (it < 0) throw IOException(end) }
            override fun read(b: ByteArray, off: Int, len: Int): Int = whole.read(b, off, len).also { if (it < 0) throw IOException(end) }
        }
    }

    companion object {
        const val KEY = "made-up-key"
        const val AT = 77L
    }
}
