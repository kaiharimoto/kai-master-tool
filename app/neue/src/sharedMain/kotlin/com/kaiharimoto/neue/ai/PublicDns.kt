package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.web.UrlGuard
import com.kaiharimoto.mastertool.core.remote.HttpClientFactory
import io.ktor.client.HttpClient
import io.ktor.client.engine.okhttp.OkHttp
import okhttp3.Dns
import okhttp3.OkHttpClient
import java.io.IOException
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.ProxySelector
import java.net.URI

/**
 * Looks a page's name up and hands on only the addresses a public page can have ([UrlGuard.addressRefused]): a name can
 * lead to this computer or its network as easily as an address can be one. OkHttp connects to what this returns and to
 * nothing else, so the address judged is the address connected to.
 *
 * Where the computer reaches the web through a proxy, the proxy looks the page's name up and this is asked for the
 * proxy's own name alone, which is usually on the network and is let by.
 */
internal class PublicDns(
    private val lookUp: Dns = Dns.SYSTEM,
    private val proxies: () -> Set<String> = ::proxyNames,
) : Dns {
    override fun lookup(hostname: String): List<InetAddress> {
        val all = lookUp.lookup(hostname)
        val public = all.filterNot { UrlGuard.addressRefused(it.address) }
        if (public.isNotEmpty() || all.isEmpty()) return public
        if (hostname.lowercase() in proxies()) return all
        // An IOException and nothing else: OkHttp closes the app over any other kind thrown here.
        throw IOException("$hostname leads to this computer or its own network, which Ai may not read.")
    }

    companion object {
        /** The app's own client, looking names up here. */
        fun client(dns: Dns = PublicDns(), more: OkHttpClient.Builder.() -> Unit = {}): HttpClient =
            HttpClientFactory.create(OkHttp.create { config { dns(dns); more() } })
    }
}

/** The names of the proxies this computer sends a page through. */
private fun proxyNames(): Set<String> = runCatching {
    ProxySelector.getDefault()?.select(URI("https://example.org/")).orEmpty()
        .mapNotNull { (it.address() as? InetSocketAddress)?.hostString?.lowercase() }.toSet()
}.getOrDefault(emptySet())
