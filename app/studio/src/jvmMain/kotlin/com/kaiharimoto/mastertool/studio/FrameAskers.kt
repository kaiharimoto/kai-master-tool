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
        return clocks.flatMap { clock -> waiters(clock) }.map(::where).distinct()
    }

    private fun waiters(clock: Any): List<Any> = fields(clock).flatMap { v ->
        when (v) {
            is Collection<*> -> v.filterNotNull()
            else -> emptyList()
        }
    }

    /** "AiAvatarKt$AiAvatar$1$1.invokeSuspend(AiAvatar.kt:102)", from the continuation a waiter holds. */
    private fun where(waiter: Any): String {
        val text = fields(waiter).firstOrNull { it.javaClass.name.contains("Continuation") }?.toString() ?: waiter.toString()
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
