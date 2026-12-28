package com.kaiharimoto.neue.platform

import com.sun.net.httpserver.HttpServer
import java.net.InetAddress
import java.net.InetSocketAddress

/** The app's own servers for programs on this computer: on its loopback alone, and closed to a request that never comes whole. */
internal object LocalHttp {
    /** How long a request may take to arrive, in seconds. How long its answer takes is not counted. */
    private const val ARRIVES = "30"

    init {
        // The JDK's server waits for ever by itself, and reads this once, as the first one is made.
        if (System.getProperty(LIMIT) == null) System.setProperty(LIMIT, ARRIVES)
    }

    /** One at [port], or at any that is free for 0. */
    fun create(port: Int = 0): HttpServer = HttpServer.create(InetSocketAddress(InetAddress.getLoopbackAddress(), port), 0)

    private const val LIMIT = "sun.net.httpserver.maxReqTime"
}
