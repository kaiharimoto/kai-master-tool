package com.kaiharimoto.mastertool.core.update

import com.kaiharimoto.mastertool.core.remote.HttpClientFactory
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import io.ktor.utils.io.ByteReadChannel

/** [GitHubReleaseApi] over an engine that asks no network: every request is answered [status] and [body], its address and headers handed to [asked]. */
internal fun answeringReleases(status: Int, body: String, asked: (String, Map<String, String?>) -> Unit = { _, _ -> }) = GitHubReleaseApi(
    HttpClientFactory.create(
        MockEngine { r ->
            asked(r.url.toString(), listOf("Accept", "X-GitHub-Api-Version").associateWith { r.headers[it] })
            respond(ByteReadChannel(body), HttpStatusCode.fromValue(status), headersOf(HttpHeaders.ContentType, "application/json"))
        },
    ),
)
