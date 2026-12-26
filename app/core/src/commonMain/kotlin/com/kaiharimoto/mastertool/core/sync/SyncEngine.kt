package com.kaiharimoto.mastertool.core.sync

import kotlinx.coroutines.CancellationException
import kotlinx.serialization.json.JsonObject

/**
 * One sync (1.0.68): read every device's manifest, decide each item ([SyncPlan]), send blobs before
 * the manifest that names them, take in what others changed, then write this device's manifest and
 * remember what was agreed. A failure part way leaves nothing half-agreed: the state is saved only at
 * the end, and the next sync redoes what did not finish — blobs already sent are simply found there.
 */
class SyncEngine(
    private val store: SyncStore,
    private val local: SyncLocal,
    private val device: String,
    private val deviceName: String,
    private val clock: () -> Long,
    /** The manifests read in earlier syncs with this store, kept by the caller between runs; null reads every one. */
    private val known: ManifestCache? = null,
) {
    suspend fun run(state: SyncState): Pair<SyncState, SyncReport> {
        // A manifest whose content stamp is the one it had when last read is that same manifest (1.0.92).
        val stamps = if (known != null) store.stamps(Sync.DEVICES) else null
        val manifests = store.list(Sync.DEVICES).filter { it.endsWith(".json") }.map { name ->
            if ('/' in name || '\\' in name) throw SyncException("Invalid device filename. Check the sync folder.")
            val stamp = stamps?.get(name)
            known?.get(name, stamp) ?: run {
                val bytes = store.read("${Sync.DEVICES}/$name") ?: throw SyncException("A device list changed during sync. Try again.")
                val m = runCatching { decoded(bytes) }
                    .getOrElse { throw SyncException("Could not read devices/$name. Wait for it to finish syncing and try again.", it) }
                if (!whole(m)) throw SyncException("Invalid or unsupported device list in devices/$name. Check the other device and sync again.")
                known?.put(name, stamp, m)
                m
            }
        }
        val names = manifests.associate { it.device to it.name.ifBlank { "another device" } }
        // A folder's own program may leave an older copy of a list beside it.
        val mine = manifests.filter { it.device == device }.maxByOrNull { it.at }
        val snapshot = local.snapshot()
        val baseItems = GuideHistory.resume(state.items, mine?.takeIf { local.published(it.at) }, snapshot)
        val remote = GuideHistory.peers(manifests, baseItems, device)
        val steps = SyncPlan.plan(baseItems, snapshot.mapValues { (_, v) -> SyncPlan.LocalMeta(v.hash, v.at) }, remote, device)

        // One inventory per pass, shared by sends, merges, active guide repairs and artwork.
        var listed: HashSet<String>? = null
        val lengths = HashMap<String, Long>()
        suspend fun blobs(): HashSet<String> = listed ?: store.list(Sync.BLOBS).toHashSet().also {
            listed = it
            lengths += store.lengths(Sync.BLOBS).orEmpty()
        }
        val agreed = HashMap(baseItems)
        var sent = 0
        var received = 0
        var merged = 0
        var conflicts = 0
        var copies = 0
        val recoveries = mutableListOf<String>()
        val aside = mutableListOf<String>()
        val unread = mutableListOf<String>()

        // A clock behind another writer must not undo an edit, or revive a deletion, on the next sync.
        fun version(path: String, hash: String, at: Long, deleted: Boolean = false): Version {
            val previous = baseItems[path]
            val peer = remote[path]
            val parent = maxOf(previous?.at ?: 0L, peer?.at ?: 0L)
            if (parent >= Long.MAX_VALUE - 1 || at == Long.MAX_VALUE) throw SyncException("A sync timestamp is invalid. Check the device clocks.")
            return Version(hash, maxOf(at, parent + 1), device, deleted, GuideHistory.of(path, previous, peer))
        }

        suspend fun current(path: String): ByteArray {
            val here = snapshot.getValue(path)
            val bytes = here.bytes()
            if (InboundPath.guideDeck(path) != null && Sha256.hex(bytes) != here.hash) {
                throw SyncException("The guide changed during sync. Sync again to include the edit.")
            }
            return bytes
        }

        suspend fun install(path: String, bytes: ByteArray?): Boolean =
            if (InboundPath.guideDeck(path) != null) local.applyGuide(path, bytes, snapshot[path]?.hash)
            else local.apply(path, bytes)

        /**
         * What this device did not place is not agreed, or its absence here would go out as a deletion (B198, B199). What it
         * holds keeps the agreement it had, and what it does not hold has none, so both are offered again at every sync.
         */
        fun refuse(path: String) {
            if (path !in snapshot) agreed.remove(path)
        }

        /** One of its sides does not read here: nothing is made of it, and it is looked at again at every sync. */
        fun waits(path: String) {
            unread += path
            refuse(path)
        }

        suspend fun send(path: String, bytes: ByteArray, at: Long): Version {
            val hash = Sha256.hex(bytes)
            val there = blobs()
            // One that stands there short was cut off as it was sent: it is sent again.
            if (hash !in there || (lengths[hash] ?: bytes.size.toLong()) != bytes.size.toLong()) {
                store.write("${Sync.BLOBS}/$hash", bytes)
                there += hash
                lengths[hash] = bytes.size.toLong()
            }
            sent++
            return version(path, hash, at)
        }

        suspend fun fetch(v: Version): ByteArray {
            if (!validHash(v.hash)) throw SyncException("A file has an invalid sync identifier. Check the other device.")
            val bytes = store.read("${Sync.BLOBS}/${v.hash}") ?: throw SyncException("A file another device sent is missing from the store. Sync that device again, then this one.")
            if (Sha256.hex(bytes) != v.hash) throw SyncException("A file in the store did not arrive whole. Try again in a moment.")
            return bytes
        }

        suspend fun recover(path: String, bytes: ByteArray) {
            val hash = Sha256.hex(bytes)
            val copy = "${Sync.GUIDE_RECOVERY}/${path.substringAfterLast('/')}/$hash.json"
            if (copy in recoveries) return
            if (snapshot[copy]?.hash != hash && !local.apply(copy, bytes)) throw SyncException("Could not keep a copy of $path. Sync again.")
            if (agreed[copy]?.content != hash || hash !in blobs()) agreed[copy] = send(copy, bytes, clock())
            recoveries += copy
        }

        suspend fun take(path: String, v: Version, republish: Boolean = false) {
            // Refused by its path alone, it is never downloaded.
            if (!local.takes(path)) return refuse(path)
            val bytes = if (v.content == null) null else fetch(v)
            if (bytes != null && !local.takes(path, bytes)) return refuse(path)
            val rule = local.rule(path)
            if (bytes != null && rule.isGuide && GuideMerge.read(rule, bytes) == null) {
                val keep = if (path in snapshot) current(path) else null
                if (keep == null || GuideMerge.read(rule, keep) == null) return waits(path)
                recover(path, bytes)
                conflicts++
                agreed[path] = send(path, keep, clock())
                return
            }
            // Settings and Prep are looked at by who holds them (`takes`).
            if (bytes != null && rule != ConflictRule.MERGE && !SyncMerges.reads(path, rule, bytes)) return waits(path)
            if (!install(path, bytes)) return refuse(path)
            if (bytes != null && path.startsWith("${Sync.GUIDE_RECOVERY}/") && path.endsWith("/${v.hash}.json")) recoveries += path
            received++
            agreed[path] = if (republish && bytes != null) send(path, bytes, clock()) else v
            if (agreed[path] === v && v.content != null && InboundPath.guideDeck(path) == null) local.took(path, v)
        }

        /**
         * The newer stands whole, and the other is put aside where both were [made] of the same thing: a device that meets the
         * store for the first time has nothing to keep.
         */
        suspend fun newer(step: SyncPlan.Step.Conflict, mine: ByteArray, theirs: ByteArray, made: Boolean) {
            val (other, from) = if (step.localWins) theirs to (names[step.remote.device] ?: "another device") else mine to deviceName
            if (made && local.keepAside(step.path, other, from)) aside += step.path
            if (step.localWins) agreed[step.path] = send(step.path, mine, step.local!!.at) else take(step.path, step.remote)
        }

        /**
         * What two edits both began from, where the store still has it. An ancestor of what is no guide is told by the first part
         * of its hash alone.
         */
        suspend fun began(hash: String?): ByteArray? {
            if (hash == null) return null
            val whole = if (hash in blobs()) hash else blobs().firstOrNull { it.length > hash.length && it.startsWith(hash) } ?: return null
            return runCatching { fetch(Version(whole)) }.getOrNull()
        }

        /**
         * What two edits that each device published unseen both began from. They may have several ancestors in common, neither of
         * which holds the other's: what any of them held was in both, so all of them made one is what tells what was taken out.
         */
        suspend fun beginning(path: String, rule: ConflictRule, remote: Version): ByteArray? {
            val ours = baseItems[path] ?: return null
            var out: ByteArray? = null
            for (hash in GuideHistory.common(path, ours, remote)) {
                val older = began(hash) ?: continue
                out = out?.let { joined(rule, null, it, older, true) ?: it } ?: older
            }
            return out
        }

        /**
         * The files of the next [steps] written ahead where the store is a folder here, those that only go out and those that only
         * come in. What does not read, or has changed by the time its step comes, is that step's to meet.
         */
        suspend fun ahead(steps: List<SyncPlan.Step>) {
            if (!store.near) return
            fun plain(path: String) = InboundPath.guideDeck(path) == null
            val out = LinkedHashMap<String, ByteArray>()
            val into = LinkedHashMap<String, ByteArray>()
            for (step in steps) runCatching {
                when (step) {
                    is SyncPlan.Step.Send -> if (plain(step.path) && snapshot.getValue(step.path).hash !in blobs()) {
                        val bytes = current(step.path)
                        out["${Sync.BLOBS}/${Sha256.hex(bytes)}"] = bytes
                    }
                    is SyncPlan.Step.Take -> if (plain(step.path) && step.version.content != null && local.takes(step.path)) into[step.path] = fetch(step.version)
                    else -> Unit
                }
            }.onFailure { if (it is CancellationException) throw it }
            if (out.isNotEmpty()) store.ahead(out)
            if (into.isNotEmpty()) local.coming(into)
        }

        for ((n, step) in steps.withIndex()) {
            if (n % AHEAD == 0) ahead(steps.subList(n, minOf(n + AHEAD, steps.size)))
            when (step) {
                is SyncPlan.Step.Agree -> if (step.path in snapshot || local.takes(step.path)) agreed[step.path] = step.version else refuse(step.path)
                is SyncPlan.Step.Send -> {
                    val bytes = current(step.path)
                    val rule = local.rule(step.path)
                    if (!SyncMerges.reads(step.path, rule, bytes)) {
                        waits(step.path)
                        continue
                    }
                    agreed[step.path] = send(step.path, bytes, step.at)
                }
                // An older build agreed what it never placed: that is not the person's deletion.
                is SyncPlan.Step.Tombstone -> if (!local.takes(step.path)) refuse(step.path) else {
                    agreed[step.path] = version(step.path, "", clock(), deleted = true)
                    sent++
                }
                is SyncPlan.Step.Take -> take(step.path, step.version, step.republish)
                is SyncPlan.Step.Conflict -> {
                    val mine = current(step.path)
                    val theirs = fetch(step.remote)
                    // Neither side is settled over one this device cannot read: both stay as they are.
                    if (!local.takes(step.path, theirs)) {
                        refuse(step.path)
                        continue
                    }
                    val rule = local.rule(step.path)
                    val here = SyncMerges.reads(step.path, rule, mine)
                    val there = SyncMerges.reads(step.path, rule, theirs)
                    // A guide's other copy is kept beside the one that reads. Of anything else nothing is made.
                    if (if (rule.isGuide) !here && !there else !here || !there) {
                        waits(step.path)
                        continue
                    }
                    conflicts++
                    when (rule) {
                        ConflictRule.GUIDE_BOOK, ConflictRule.GUIDE_NOTES -> {
                            val base = step.base?.takeIf { it.content != null && it.hash in blobs() }?.let { fetch(it) }
                            val result = SyncMerges.guide(rule, base, mine, theirs, step.localWins)
                            if (result.recover || (step.base?.content != null && base == null)) {
                                recover(step.path, mine)
                                recover(step.path, theirs)
                            }
                            if (!result.bytes.contentEquals(mine) && !install(step.path, result.bytes)) {
                                refuse(step.path)
                                continue
                            }
                            agreed[step.path] = send(step.path, result.bytes, clock())
                            merged++
                        }
                        ConflictRule.MERGE, ConflictRule.ENTRIES, ConflictRule.REPORTS, ConflictRule.PREDICTIONS, ConflictRule.PLAYBOOK, ConflictRule.LEDGER, ConflictRule.SCHEDULES, ConflictRule.BRAIN_MARKS, ConflictRule.BRAIN_ARCHIVE, ConflictRule.FEEDBACK, ConflictRule.SUGGESTIONS, ConflictRule.SHOOTOUT -> {
                            val base = if (step.apart) beginning(step.path, rule, step.remote) else began(step.base?.content)
                            // Where both devices settle the same two, each makes the same of them, whichever side it stands on.
                            val turned = step.apart && !step.localWins
                            val result = if (turned) joined(rule, base, theirs, mine, true) else joined(rule, base, mine, theirs, step.localWins)
                            if (result == null) {
                                // Not JSON on one side: the newer wins whole.
                                newer(step, mine, theirs, made = true)
                            } else if (result.contentEquals(theirs)) {
                                take(step.path, step.remote, republish = step.base != baseItems[step.path])
                            } else {
                                if (!install(step.path, result)) {
                                    refuse(step.path)
                                    continue
                                }
                                agreed[step.path] = send(step.path, result, clock())
                                merged++
                            }
                        }
                        ConflictRule.KEEP_BOTH -> {
                            if (step.localWins) {
                                if (local.keepCopy(step.path, theirs, names[step.remote.device] ?: "another device")) copies++
                                agreed[step.path] = send(step.path, mine, step.local!!.at)
                            } else {
                                if (local.keepCopy(step.path, mine, deviceName)) copies++
                                take(step.path, step.remote)
                            }
                        }
                        ConflictRule.NEWER -> newer(step, mine, theirs, made = step.base != null || step.apart)
                    }
                }
            }
        }

        // A partial store restore can leave a correct manifest pointing to a missing blob.
        for ((path, v) in agreed) {
            if (v.content == null || InboundPath.guideDeck(path) == null || snapshot[path]?.hash != v.content || v.hash in blobs()) continue
            store.write("${Sync.BLOBS}/${v.hash}", current(path))
            blobs() += v.hash
            sent++
        }
        local.syncGuideArt(store, agreed, listed)
        val now = clock()
        val manifest = Manifest(device, deviceName, now, agreed)
        if (mine == null || mine.items != agreed || mine.name != deviceName) {
            local.publishes(now)
            store.write("${Sync.DEVICES}/$device.json", Sync.json.encodeToString(Manifest.serializer(), manifest).encodeToByteArray())
        }
        val others = manifests.filter { it.device != device }
        val books = agreed.filter { (path, v) -> v.content != null && path.endsWith(".book.json") && InboundPath.guideDeck(path) != null }
        val peers = books.keys.associateWith { path ->
            val prefix = path.removeSuffix("book.json")
            val files = listOf(path, "${prefix}notes.json", "${prefix}suggestions.json")
            others.filter { m -> files.all { m.items[it]?.content == agreed[it]?.content } }.map { it.name.ifBlank { "another device" } }
        }
        val presentations = agreed.filter { (path, v) -> v.content != null && path.startsWith("present/") }
            .mapValues { (path, v) ->
                others.filter { it.items[path]?.content == v.content }.mapTo(mutableSetOf()) { it.device }
            }
        val report = SyncReport(sent, received, merged, conflicts, copies, now,
            others.map { it.name.ifBlank { "another device" } }, recoveries, peers, presentations, names - device, aside, unread)
        return SyncState(device, agreed, now) to report
    }

    private val ConflictRule.isGuide get() = this == ConflictRule.GUIDE_BOOK || this == ConflictRule.GUIDE_NOTES

    /** Two copies made one by the item's rule; null when one side does not read, which is never merged into. */
    private fun joined(rule: ConflictRule, base: ByteArray?, mine: ByteArray, theirs: ByteArray, mineNewer: Boolean): ByteArray? = when (rule) {
        ConflictRule.ENTRIES -> SyncMerges.entries(base, mine, theirs, mineNewer)
        ConflictRule.REPORTS -> SyncMerges.reports(mine, theirs)
        ConflictRule.PREDICTIONS -> SyncMerges.predictions(base, mine, theirs)
        ConflictRule.PLAYBOOK -> SyncMerges.playbook(base, mine, theirs)
        ConflictRule.LEDGER -> SyncMerges.ledger(base, mine, theirs)
        ConflictRule.SCHEDULES -> SyncMerges.schedules(base, mine, theirs)
        ConflictRule.BRAIN_MARKS -> SyncMerges.brainMarks(base, mine, theirs)
        ConflictRule.BRAIN_ARCHIVE -> SyncMerges.brainArchive(base, mine, theirs)
        ConflictRule.FEEDBACK -> SyncMerges.feedback(mine, theirs)
        ConflictRule.SUGGESTIONS -> SyncMerges.suggestions(base, mine, theirs)
        ConflictRule.SHOOTOUT -> SyncMerges.shootout(base, mine, theirs)
        else -> merge(base, mine, theirs, mineNewer)
    }

    private fun merge(base: ByteArray?, mine: ByteArray, theirs: ByteArray, localNewer: Boolean): ByteArray? {
        fun obj(b: ByteArray?) = b?.let { runCatching { Sync.json.parseToJsonElement(it.decodeToString()) as? JsonObject }.getOrNull() }
        val l = obj(mine) ?: return null
        val r = obj(theirs) ?: return null
        val merged = JsonMerge.threeWay(obj(base), l, r, localNewer)
        return Sync.json.encodeToString(JsonObject.serializer(), merged).encodeToByteArray()
    }

    companion object {
        /** So many steps are looked at ahead: their files are held in memory. */
        private const val AHEAD = 32

        private fun validHash(hash: String) = hash.length == 64 && hash.all { it in 'a'..'f' || it in '0'..'9' }

        private fun decoded(bytes: ByteArray): Manifest =
            Sync.json.decodeFromString(Manifest.serializer(), bytes.decodeToString(throwOnInvalidSequence = true))

        /** Whether [m] is a list this app understands, with nothing in it that no device writes. */
        private fun whole(m: Manifest): Boolean = m.format == Manifest.FORMAT && m.device.isNotBlank() && m.items.values.none {
            it.at == Long.MAX_VALUE || (if (it.deleted) it.hash.isNotEmpty() else !validHash(it.hash))
        }

        /** The device's list that [bytes] are, or null where no sync can be made with them. */
        internal fun list(bytes: ByteArray): Manifest? = runCatching { decoded(bytes) }.getOrNull()?.takeIf(::whole)
    }
}

/**
 * The device manifests read in earlier syncs with one store, by name, each with the content stamp it
 * was read under ([SyncStore.stamps]). One sync at a time uses it; a manifest with no stamp is never kept.
 */
class ManifestCache {
    private val known = HashMap<String, Pair<String, Manifest>>()

    /** The manifest [name] held when its stamp was [stamp], or null when it is not known so. */
    fun get(name: String, stamp: String?): Manifest? = stamp?.let { s -> known[name]?.takeIf { it.first == s }?.second }

    fun put(name: String, stamp: String?, manifest: Manifest) {
        if (stamp == null) known.remove(name) else known[name] = stamp to manifest
    }
}
