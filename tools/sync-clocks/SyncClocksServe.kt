package com.kaiharimoto.mastertool.core.sync

import kotlinx.coroutines.runBlocking
import kotlinx.serialization.decodeFromString
import kotlinx.serialization.encodeToString
import java.io.DataInputStream
import java.io.DataOutputStream
import java.io.EOFException
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.util.TreeMap
import kotlin.concurrent.thread
import kotlin.test.Test
import kotlin.test.assertEquals

/** A device of `mixed.rs` whose sync is this app's own engine: `tools/sync-clocks/README.md`. The play asks for one sync at a time. */
class SyncClocksServe {
    private class Asked(from: DataInputStream) : SyncStore, SyncLocal {
        val name = from.text()
        val now = from.readLong()
        var left = from.readLong()
        val state = Sync.json.decodeFromString<SyncState>(from.text())
        val sent = from.all { readLong() }
        val taken = from.all { Sync.json.decodeFromString<Taken>(text()) }
        val items = TreeMap<String, Pair<String, Long>>().also { all -> from.all { text() to (text() to readLong()) }.forEach { (path, item) -> all[path] = item } }
        val store = TreeMap<String, ByteArray>().also { all -> from.all { text() to bytes() }.forEach { (file, bytes) -> all[file] = bytes } }
        val put = ArrayList<String>()
        val aside = ArrayList<String>()
        val laid = SyncTaken.over(state, taken)

        private fun asked() {
            if (left == 0L) throw SyncException("The store went away.")
            left--
        }
        override val label = "a folder"
        override suspend fun list(folder: String): List<String> {
            asked()
            return store.keys.filter { it.startsWith("$folder/") }.map { it.removePrefix("$folder/") }
        }
        override suspend fun read(name: String): ByteArray? {
            asked()
            return store[name]
        }
        override suspend fun write(name: String, bytes: ByteArray) {
            asked()
            store[name] = bytes
            put += name
        }
        override suspend fun delete(name: String) { store.remove(name) }
        override suspend fun settle() = Unit

        override fun publishes(at: Long) { sent += at }
        override fun published(at: Long) = at in sent
        private fun says(path: String, version: Version, was: Was?) {
            taken += Taken("", mapOf(path to version), state.lastSync, if (was == null) emptyMap() else mapOf(path to was))
        }
        override fun took(path: String, version: Version) = says(path, version, null)
        override suspend fun deletes(path: String, version: Version, was: Was?) = says(path, version, was)
        override fun undone(items: Map<String, Version>, snapshot: Map<String, LocalItem>) = SyncTaken.stands(items, laid.undone, snapshot)
        override suspend fun snapshot() = items.mapValues { (_, v) -> LocalItem.of(v.first.encodeToByteArray(), v.second) }
        override suspend fun apply(path: String, bytes: ByteArray?): Boolean {
            if (bytes == null) items.remove(path) else items[path] = bytes.decodeToString() to now
            return true
        }
        override suspend fun keepCopy(path: String, bytes: ByteArray, from: String) = apply("$path.${Sha256.hex(bytes).take(8)}", bytes)
        override suspend fun keepAside(path: String, bytes: ByteArray, from: String) = aside.add(bytes.decodeToString())
    }

    /** One sync, and what the device holds after it, whether it came to its end or not. */
    private fun answer(from: DataInputStream, to: DataOutputStream) {
        val d = Asked(from)
        val next = runBlocking {
            try {
                SyncEngine(d, d, d.name.lowercase(), d.name, { d.now }).run(d.laid.state).first
            } catch (e: SyncException) {
                if (d.left != 0L) throw e
                null
            }
        }
        if (next != null) {
            d.taken.clear()
            d.sent.clear()
        }
        to.writeLong(d.left)
        to.text(Sync.json.encodeToString(next ?: d.state))
        to.all(d.sent) { writeLong(it) }
        to.all(d.taken) { text(Sync.json.encodeToString(it)) }
        to.all(d.items.entries) { (path, item) -> text(path); text(item.first); writeLong(item.second) }
        to.all(d.store.entries) { (file, bytes) -> text(file); bytes(bytes) }
        to.all(d.put) { text(it) }
        to.all(d.aside) { text(it) }
        to.flush()
    }

    private fun serve(socket: Socket) = socket.use {
        socket.tcpNoDelay = true
        val from = DataInputStream(socket.getInputStream().buffered())
        val to = DataOutputStream(socket.getOutputStream().buffered())
        while (true) try { answer(from, to) } catch (_: EOFException) { break }
    }

    /** Serves for as long as the play goes on, which it starts itself. */
    @Test
    fun serves() {
        val play = System.getenv("PLAY") ?: return
        val door = ServerSocket(0, 50, InetAddress.getLoopbackAddress())
        thread(isDaemon = true) { while (true) { val one = door.accept(); thread(isDaemon = true) { serve(one) } } }
        val run = ProcessBuilder(play.split('\n')).inheritIO()
        run.environment()["KOTLIN"] = door.localPort.toString()
        assertEquals(0, run.start().waitFor())
    }

    private companion object {
        fun DataInputStream.bytes() = ByteArray(readInt()).also(::readFully)
        fun DataInputStream.text() = bytes().decodeToString()
        fun <T> DataInputStream.all(one: DataInputStream.() -> T): MutableList<T> = MutableList(readInt()) { one() }
        fun DataOutputStream.bytes(bytes: ByteArray) { writeInt(bytes.size); write(bytes) }
        fun DataOutputStream.text(text: String) = bytes(text.encodeToByteArray())
        fun <T> DataOutputStream.all(of: Collection<T>, one: DataOutputStream.(T) -> Unit) { writeInt(of.size); of.forEach { one(it) } }
    }
}
