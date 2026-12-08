package com.kaiharimoto.neue.perf

import java.lang.reflect.Modifier
import java.util.IdentityHashMap

/**
 * Whether an `ImageComposeScene` asks for a frame as a window would draw one: a draw pending or the recomposer's work (a
 * frame awaited, a recomposition), and not an app coroutine resumed from a delay, which `hasInvalidations()` counts too and
 * a window only runs. The studio's FrameAskers.wantsFrame, for the tests.
 */
internal object SceneFrames {
    fun wants(root: Any): Boolean? = runCatching {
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

    private fun walk(o: Any, seen: IdentityHashMap<Any, Unit>, depth: Int, visit: (Any) -> Unit) {
        if (depth > DEPTH || seen.put(o, Unit) != null) return
        if (o.javaClass.name.startsWith("java.") && o !is Collection<*> && o !is Map<*, *>) return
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
                runCatching { f.isAccessible = true; f.get(o) }.getOrNull()?.let { out += it }
            }
            c = c.superclass
        }
        return out
    }

    private const val DEPTH = 7
}
