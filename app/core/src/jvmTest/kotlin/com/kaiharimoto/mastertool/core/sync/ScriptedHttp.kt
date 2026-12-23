package com.kaiharimoto.mastertool.core.sync

import com.kaiharimoto.mastertool.core.remote.HttpClientFactory
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.client.engine.mock.toByteArray
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf

/** One request a store made, as it reached the engine. */
class ScriptedRequest(val method: String, val url: String, val headers: Map<String, String>, val type: String?, val body: ByteArray)

/**
 * The app's own client over answers written beforehand, for the Rust rewrite's `sync-cloud` lane: each request is kept in
 * [asked] and given the next of [answers], a status and a body; a null, and every request after the last, is a service that
 * cannot be reached. No socket is opened.
 */
class ScriptedHttp(private val answers: List<Pair<Int, ByteArray>?>) {
    val asked = ArrayList<ScriptedRequest>()

    val client = HttpClientFactory.create(MockEngine { req ->
        val held = listOf("Authorization", "Depth").mapNotNull { h -> req.headers[h]?.let { h to it } }.toMap()
        asked += ScriptedRequest(req.method.value, req.url.toString(), held, req.body.contentType?.toString() ?: req.headers["Content-Type"], req.body.toByteArray())
        val (status, body) = answers.getOrNull(asked.size - 1) ?: throw IllegalStateException("no answer")
        respond(body, HttpStatusCode.fromValue(status), headersOf("Content-Type", "application/json"))
    })
}
