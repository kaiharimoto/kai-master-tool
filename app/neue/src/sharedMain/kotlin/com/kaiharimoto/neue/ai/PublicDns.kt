package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.web.UrlGuard
import com.kaiharimoto.mastertool.core.remote.HttpClientFactory
import io.ktor.client.HttpClient
import io.ktor.client.engine.okhttp.OkHttp
import okhttp3.Dns
import okhttp3.Interceptor
import okhttp3.OkHttpClient
import okhttp3.Response
import java.io.IOException
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.ProxySelector
import java.net.Socket
import java.net.SocketAddress
import java.net.URI
import javax.net.SocketFactory

/**
 * Looks a page's name up and hands on only the addresses a public page can have ([UrlGuard.addressRefused]). A host written
 * in numbers is never looked up, so [PublicSockets] asks the same of every address as it is opened.
 *
 * Where the computer reaches the web through a proxy, the proxy looks the page's name up, and these are asked for the
 * proxy's own address alone, which is usually on the network and is let by.
 *
 * What is left: a device at home that has a public IPv6 address of its own, and a public name that a proxy itself looks up
 * to an address of its network. Neither can be told from a page here.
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
        /**
         * The address as OkHttp reads it, judged once more before anything is opened: behind a proxy its name is all that
         * is ever sent, so there is nothing later to judge.
         */
        private fun judged(chain: Interceptor.Chain): Response {
            UrlGuard.refusal(chain.request().url.toString())?.let { throw IOException(it) }
            return chain.proceed(chain.request())
        }

        /** The app's own client, looking names up here. */
        fun client(dns: Dns = PublicDns(), proxies: () -> Set<String> = ::proxyNames, more: OkHttpClient.Builder.() -> Unit = {}): HttpClient =
            HttpClientFactory.create(OkHttp.create { config { addInterceptor(::judged); dns(dns); socketFactory(PublicSockets(proxies)); more() } })
    }
}

/** Sockets that open no address of this computer's or its network's, but a proxy's: what is judged is what is opened. */
internal class PublicSockets(private val proxies: () -> Set<String>) : SocketFactory() {
    private inner class Judged : Socket() {
        override fun connect(endpoint: SocketAddress?) = connect(endpoint, 0)

        override fun connect(endpoint: SocketAddress?, timeout: Int) {
            val to = endpoint as? InetSocketAddress
            val address = to?.address ?: throw IOException("That address could not be looked up.")
            if (UrlGuard.addressRefused(address.address) && setOf(to.hostString.lowercase(), address.hostAddress).none { it in proxies() }) {
                throw IOException("${to.hostString} is on this computer or its own network, which Ai may not read.")
            }
            super.connect(endpoint, timeout)
        }
    }

    override fun createSocket(): Socket = Judged()
    override fun createSocket(host: String, port: Int): Socket = Judged().apply { connect(InetSocketAddress(host, port)) }
    override fun createSocket(host: InetAddress, port: Int): Socket = Judged().apply { connect(InetSocketAddress(host, port)) }
    override fun createSocket(host: String, port: Int, localHost: InetAddress, localPort: Int): Socket =
        Judged().apply { bind(InetSocketAddress(localHost, localPort)); connect(InetSocketAddress(host, port)) }
    override fun createSocket(host: InetAddress, port: Int, localHost: InetAddress, localPort: Int): Socket =
        Judged().apply { bind(InetSocketAddress(localHost, localPort)); connect(InetSocketAddress(host, port)) }
}

/** The names of the proxies this computer sends a page through. */
private fun proxyNames(): Set<String> = runCatching {
    ProxySelector.getDefault()?.select(URI("https://example.org/")).orEmpty()
        .mapNotNull { (it.address() as? InetSocketAddress)?.hostString?.lowercase() }.toSet()
}.getOrDefault(emptySet())
