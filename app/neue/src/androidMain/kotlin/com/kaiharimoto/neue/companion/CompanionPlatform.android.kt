package com.kaiharimoto.neue.companion

import android.content.Intent
import android.content.pm.ShortcutInfo
import android.content.pm.ShortcutManager
import android.graphics.drawable.Icon
import android.os.SystemClock
import com.kaiharimoto.neue.platform.Platform

internal actual fun companionElapsedMillis(): Long = SystemClock.elapsedRealtime()

internal actual fun canPinCompanion(): Boolean = runCatching {
    Platform.context.getSystemService(ShortcutManager::class.java)?.isRequestPinShortcutSupported == true
}.getOrDefault(false)

internal actual fun pinCompanion(): Boolean = runCatching {
    val context = Platform.context
    val manager = context.getSystemService(ShortcutManager::class.java) ?: return false
    if (!manager.isRequestPinShortcutSupported) return false
    val launch = context.packageManager.getLaunchIntentForPackage(context.packageName) ?: return false
    val shortcut = ShortcutInfo.Builder(context, "duel-companion")
        .setShortLabel("Companion")
        .setLongLabel("Duel Companion")
        .setIcon(Icon.createWithResource(context, com.kaiharimoto.neue.R.drawable.ic_duel_companion))
        .setIntent(Intent(OPEN_COMPANION).setComponent(launch.component).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        .build()
    manager.requestPinShortcut(shortcut, null)
}.getOrDefault(false)
