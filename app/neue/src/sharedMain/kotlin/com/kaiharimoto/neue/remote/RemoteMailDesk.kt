package com.kaiharimoto.neue.remote

import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevice
import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevices
import com.kaiharimoto.mastertool.core.ai.remote.RemoteFeed
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMail
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessage
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmFeed
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeepJournal
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeeperCalibration
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.ai.SecretStore
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * The desk's side of the remote through sync (2026-12, [RemoteMail]): after each sync, every paired phone's letters judged —
 * signed, in order, never twice — and each applied by the desk's own means ([RemoteDesk.apply]), as the door applies a
 * message; what it did written back for the phone, and the feed written for a phone with no line to the desk. The numbers
 * seen are written before anything is applied, so a crash in the middle never applies a letter twice. Desk only.
 */
internal suspend fun AiState.remoteMailDesk(now: Long = System.currentTimeMillis()) {
    if (!crews.here) return
    val devices = RemoteDevices.read(files.read(RemoteDevices.PATH))
    if (devices.isEmpty()) return
    val desk = RemoteDesk(this)
    // What the desk writes is sealed with its own TLS key, the one its phones pinned (the review of slice 11).
    val identity = withContext(Dispatchers.IO) { RemoteServer.identity(SecretStore::get, SecretStore::put, "Neue Master Tool") }
    // The numbers seen could not be read: taken for none, every letter would be applied again. The next sync asks again.
    val seen = RemoteMail.readSeen(runCatching { files.readToChange(RemoteMail.SEEN) }.getOrElse { return })
    val letters = withContext(Dispatchers.IO) {
        devices.flatMap { d ->
            // The next few by number, each checked for size before it is read (the red team on 680dbe9c).
            val folder = files.file("mail/${RemoteMail.folder(d.fingerprint)}")
            RemoteMail.toRead(folder.list()?.toList().orEmpty(), seen[d.fingerprint] ?: 0L).mapNotNull { name ->
                val f = folder.resolve(name)
                if (!f.isFile || f.length() > RemoteMail.LETTER_BYTES) null else runCatching { RemoteMail.read(f.readText()) }.getOrNull()
                    // A letter speaks for the phone whose folder it is in, and no other (the re-check of f3caf14a).
                    ?.takeIf { it.phone == d.fingerprint }
            }
        }
    }
    val (judged, next) = RemoteMail.judge(letters, devices, seen, desk.profiles, now, RemoteServer.ECDSA)
    files.write(RemoteMail.SEEN, RemoteMail.writeSeen(next))
    judged.groupBy { it.letter.phone }.forEach { (phone, mine) ->
        val device = devices.first { it.fingerprint == phone }
        val path = RemoteMail.replies(phone)
        // Its size before it is read (the re-check of f3caf14a): one past any the desk writes is no replies.
        val big = withContext(Dispatchers.IO) { files.file(path).length() > PhoneRemote.SYNCED_MOST }
        val replies = if (big) emptyList() else RemoteMail.readReplies(MailSeal.open(files.read(path), path, identity.fingerprint))
        val answered = replies.map { it.seq }.toSet()
        // A letter already answered (seen again at a later sync) is answered once.
        val fresh = lettersDone(device, mine.filter { it.letter.seq !in answered }, now, { RemoteDevices.read(files.read(RemoteDevices.PATH)) }) { m ->
            withContext(Dispatchers.Main) { desk.apply(device, m) }
        }
        if (fresh.isNotEmpty()) {
            files.write(path, MailSeal.seal(identity, path, RemoteMail.writeReplies(replies + fresh)), whole = true)
            if (h.sync.prefs.auto) h.sync.syncNow(quiet = true)
        }
    }
    // How far the work has come goes with the next sync there is, and calls none.
    showPhones(desk, identity, now, whole = false)
}

/**
 * Before each sync, and each look whether one is needed: where the desk is another than it was at the last, what its phones are shown is
 * written, so that this sync carries it. At rest nothing else would say so (B1190). It asks no network. Unless [whole], how far the work
 * has come is no news ([RemoteMail.feedRests]): it would call a sync of its own.
 */
internal suspend fun AiState.remoteTells(whole: Boolean, now: Long = System.currentTimeMillis()) {
    if (!crews.here || !h.neue.prefs.ai.enabled || RemoteDevices.read(files.read(RemoteDevices.PATH)).isEmpty()) return
    val desk = RemoteDesk(this)
    val words = RemoteFeed.encode(withContext(Dispatchers.Main) { desk.feed() })
    if (!whole && RemoteMail.feedRests(remoteSaid, words, now)) return
    showPhones(desk, withContext(Dispatchers.IO) { RemoteServer.identity(SecretStore::get, SecretStore::put, "Neue Master Tool") }, now, whole)
    remoteSaid = words
}

/** What every phone is shown, written only where it says something else than what stands there sealed (B1190). */
private suspend fun AiState.showPhones(desk: RemoteDesk, identity: DeskCertificate.Made, now: Long, whole: Boolean) {
    // The feed is written only while Ai is on: off, the phone is shown nothing of it.
    if (!h.neue.prefs.ai.enabled) return
    // Heavy Swarm's part of the sealed feed is read fresh, off the frame thread (the X.4 review): never the last one the
    // phone's live feed happened to read, which is empty on the first sync after launch.
    val feed = withContext(Dispatchers.Main) { desk.feed() }.let { f ->
        if (h.neue.prefs.ai.heavySwarm && h.swarmStarted) f.copy(swarm = SwarmFeed.decode(SwarmFeed.encode(h.swarm.feed()))) else f
    }
    suspend fun put(path: String, words: String, stands: (String?) -> Boolean) = withContext(Dispatchers.IO) {
        val there = if (files.file(path).length() > PhoneRemote.SYNCED_MOST) null else MailSeal.open(files.read(path), path, identity.fingerprint)
        if (!stands(there)) files.write(path, MailSeal.seal(identity, path, words), whole = true)
    }
    RemoteFeed.encode(feed).let { words -> put(RemoteMail.FEED, words) { if (whole) RemoteMail.feedStands(it, words, now) else RemoteMail.feedRests(it, words, now) } }
    // Heavy Swarm's journal in sealed pages (Phase X, X.md §5.7): 50 entries a page, the newest 400; each file one writer.
    if (h.neue.prefs.ai.heavySwarm && h.swarmStarted) {
        val swarm = h.swarm
        swarm.campaignIds().forEach { c ->
            val all = swarm.journal(c)
            val reversed = all.mapNotNull { it.reverses }.toSet()
            val standing = KeepJournal.standing(all)
            val rows = KeepJournal.decisions(all).map { e -> SwarmFeed.row(e, KeeperCalibration.of(e).id, e.n in reversed, standing[e.draft]) }
            SwarmFeed.pages(rows).forEachIndexed { k, page ->
                val words = SwarmFeed.encodePage(page)
                put(SwarmFeed.pagePath(c, k), words) { it == words }
            }
        }
    }
}

/**
 * [judged], one phone's, each done by [apply] in order, and what is said of each. The phone is looked for among [paired]
 * again before each, as the line asks before each message: one unpaired meanwhile has no more of its letters done.
 */
internal suspend fun lettersDone(
    device: RemoteDevice,
    judged: List<RemoteMail.Judged>,
    now: Long,
    paired: suspend () -> List<RemoteDevice>,
    apply: suspend (RemoteMessage) -> String,
): List<RemoteMail.Reply> = judged.map { j ->
    val m = j.message
    val here = m == null || paired().any { it.fingerprint == device.fingerprint && it.approvalKey == device.approvalKey }
    val said = when {
        m == null -> "Refused: ${j.refusal}"
        !here -> "Refused: this phone is not paired with the desk"
        else -> runCatching { apply(m) }.fold({ it }, { "Not done: ${it.message}" })
    }
    RemoteMail.Reply(j.letter.seq, now, m != null && here && !said.startsWith("Not done"), said)
}
