package com.kaiharimoto.mastertool.studio

import java.lang.reflect.Modifier
import java.util.IdentityHashMap

/**
 * Who is waiting for a frame now (`docs/PERFORMANCE.md` §1): every coroutine suspended in `withFrameNanos` on the
 * scene's frame clocks, named by the place it suspended. A page that asks for frames at rest is then a list of source
 * lines, not a guess.
 *
 * Compose keeps those waiters inside its frame clocks (`BroadcastFrameClock`), out of any public API, so the studio finds
 * them by walking fields from the scene. It is the studio's alone, never shipped. When a Compose upgrade moves the fields,
 * it finds nothing and says so, and the count of frames still holds the law.
 */
internal object FrameAskers {
    fun of(root: Any): List<String> {
        val clocks = ArrayList<Any>()
        walk(root, IdentityHashMap(), 0) { if (it.javaClass.name.endsWith("BroadcastFrameClock")) clocks += it }
        // The recomposer idling in awaitWorkAvailable holds a continuation too, at every reading: it waits for work, not a frame.
        return clocks.flatMap { clock -> waiters(clock) }.map(::where).filterNot { "Recomposer\$runRecomposeAndApplyChanges" in it }.distinct()
    }

    /**
     * Whether the scene would draw a frame now, as a window decides it, or null when it cannot be read. `hasInvalidations()`
     * also counts a task waiting on the composition's effect dispatcher: any coroutine of the app resuming from a `delay`.
     * A window draws for neither of those; it draws when its frame clock has awaiters or snapshot state changed
     * (`BaseComposeScene.hasPendingDraws`), or when the recomposer has work of its own (`Recomposer.hasPendingWork`).
     */
    fun wantsFrame(root: Any): Boolean? = runCatching {
        var draws: Boolean? = null
        var recompose = false
        walk(root, IdentityHashMap(), 0) { o ->
            var c: Class<*>? = o.javaClass
            while (c != null && draws == null) {
                if (c.name == "androidx.compose.ui.scene.BaseComposeScene") {
                    draws = c.getDeclaredField("hasPendingDraws").apply { isAccessible = true }.getBoolean(o)
                }
                c = c.superclass
            }
            if (o.javaClass.name == "androidx.compose.runtime.Recomposer") {
                recompose = recompose || (o.javaClass.getMethod("getHasPendingWork").invoke(o) as Boolean)
            }
        }
        draws?.let { it || recompose }
    }.getOrNull()

    /** The scene's and its owners' flags that are set now (needs layout, a draw pending…): why it has invalidations. */
    fun sceneFlags(root: Any): List<String> {
        val out = ArrayList<String>()
        walk(root, IdentityHashMap(), 0) { o ->
            val n = o.javaClass.name
            if (n.startsWith("androidx.compose.ui.scene.") || n.contains("RootNodeOwner") || n.contains("MeasureAndLayoutDelegate")) {
                var c: Class<*>? = o.javaClass
                while (c != null) {
                    c.declaredFields.filter { (it.type == java.lang.Boolean.TYPE) && !java.lang.reflect.Modifier.isStatic(it.modifiers) }.forEach { f ->
                        if (runCatching { f.isAccessible = true; f.getBoolean(o) }.getOrDefault(false)) out += "${o.javaClass.simpleName}.${f.name}"
                    }
                    c = c.superclass
                }
            }
        }
        return out.distinct()
    }

    /**
     * What the recomposer holds to do (`snapshotInvalidations`: the state objects whose change it will recompose for;
     * `compositionInvalidations`: compositions invalidated directly), in words: when the recomposer is what waits for a
     * frame, this says why.
     */
    fun recomposerWork(root: Any): List<String> {
        val out = ArrayList<String>()
        walk(root, IdentityHashMap(), 0) { o ->
            if (o.javaClass.name == "androidx.compose.runtime.Recomposer") {
                var c: Class<*>? = o.javaClass
                while (c != null) {
                    c.declaredFields.filter { it.name.contains("Invalidation") || it.name.contains("AwaitingApply") }.forEach { f ->
                        val v = runCatching { f.isAccessible = true; f.get(o) }.getOrNull()
                        val items = contents(v)
                        if (items.isNotEmpty()) out += "${f.name}: " + items.joinToString(" | ") { describe(it) }
                    }
                    c = c.superclass
                }
            }
        }
        return out
    }

    /** The elements of a Compose collection (MutableVector, ScatterSet…) or a java one, by its backing array. */
    private fun contents(v: Any?): List<Any> = when (v) {
        null -> emptyList()
        is Collection<*> -> v.filterNotNull()
        else -> fields(v).filterIsInstance<Array<*>>().flatMap { it.filterNotNull() }.filter { !it.javaClass.name.startsWith("java.") }
    }

    /** A composition in a few words: its class, and its parent context's, and the first source info it holds. */
    private fun describe(o: Any): String {
        val f = fields(o)
        val parent = f.firstOrNull { it.javaClass.name.contains("CompositionContext") || it.javaClass.name.contains("Recomposer") }
        val info = Regex("""C\(([A-Za-z0-9_]+)\)""").findAll(runCatching { o.toString() + f.joinToString { it.toString().take(2000) } }.getOrDefault("")).map { it.groupValues[1] }.distinct().take(8).toList()
        return "${o.javaClass.simpleName}(parent ${parent?.javaClass?.name ?: "?"}${if (info.isNotEmpty()) ", " + info.joinToString(",") else ""})"
    }

    /**
     * The continuations a clock holds, whatever keeps them: Compose 1.11 keeps its waiters in an `AwaiterQueue` of
     * androidx.collection lists, not a java Collection, so the walk goes to any continuation within a few fields.
     */
    private fun waiters(clock: Any): List<Any> {
        val found = ArrayList<Any>()
        fun go(o: Any, seen: IdentityHashMap<Any, Unit>, depth: Int) {
            if (depth > 5 || seen.put(o, Unit) != null) return
            if (o.javaClass.name.contains("CancellableContinuation")) {
                found += o
                return
            }
            val next: List<Any> = when (o) {
                is Array<*> -> o.filterNotNull()
                is Collection<*> -> o.filterNotNull()
                else -> if (o.javaClass.name.startsWith("java.")) emptyList() else fields(o)
            }
            next.forEach { go(it, seen, depth + 1) }
        }
        go(clock, IdentityHashMap(), 0)
        return found
    }

    /** "AiAvatarKt$AiAvatar$1$1.invokeSuspend(AiAvatar.kt:102)", from a waiting continuation. */
    private fun where(waiter: Any): String {
        val text = waiter.toString()
        return Regex("""Continuation at ([^\])]+\))""").find(text)?.groupValues?.get(1) ?: text.take(240)
    }

    private fun walk(o: Any, seen: IdentityHashMap<Any, Unit>, depth: Int, visit: (Any) -> Unit) {
        if (depth > DEPTH || seen.put(o, Unit) != null) return
        val name = o.javaClass.name
        if (name.startsWith("java.") && o !is Collection<*> && o !is Map<*, *>) return
        visit(o)
        val next: List<Any> = when (o) {
            is Collection<*> -> o.filterNotNull().take(64)
            is Map<*, *> -> o.values.filterNotNull().take(64)
            else -> fields(o)
        }
        next.forEach { walk(it, seen, depth + 1, visit) }
    }

    private fun fields(o: Any): List<Any> {
        val out = ArrayList<Any>()
        var c: Class<*>? = o.javaClass
        while (c != null && c != Any::class.java) {
            for (f in c.declaredFields) {
                if (Modifier.isStatic(f.modifiers) || f.type.isPrimitive) continue
                val v = runCatching { f.isAccessible = true; f.get(o) }.getOrNull() ?: continue
                out += v
            }
            c = c.superclass
        }
        return out
    }

    private const val DEPTH = 7
}
