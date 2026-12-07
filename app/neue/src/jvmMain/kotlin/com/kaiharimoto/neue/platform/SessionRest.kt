package com.kaiharimoto.neue.platform

import com.kaiharimoto.neue.kit.Ambient
import java.awt.Desktop
import java.awt.desktop.ScreenSleepEvent
import java.awt.desktop.ScreenSleepListener
import java.awt.desktop.SystemSleepEvent
import java.awt.desktop.SystemSleepListener
import java.awt.desktop.UserSessionEvent
import java.awt.desktop.UserSessionListener

/**
 * Where the system says nobody is there, ambient motion rests at once (`docs/PERFORMANCE.md` §1): the session locked or
 * switched away from, the system or the screen asleep. AWT reports these through `java.awt.Desktop` on macOS only; where
 * an event is not supported nothing is registered, and the window's lost focus and the clock do the work.
 */
object SessionRest {
    fun listen() {
        runCatching {
            if (!Desktop.isDesktopSupported()) return
            val d = Desktop.getDesktop()
            if (d.isSupported(Desktop.Action.APP_EVENT_USER_SESSION)) {
                d.addAppEventListener(object : UserSessionListener {
                    override fun userSessionDeactivated(e: UserSessionEvent) = Ambient.gone()
                    override fun userSessionActivated(e: UserSessionEvent) = Ambient.input()
                })
            }
            if (d.isSupported(Desktop.Action.APP_EVENT_SYSTEM_SLEEP)) {
                d.addAppEventListener(object : SystemSleepListener {
                    override fun systemAboutToSleep(e: SystemSleepEvent) = Ambient.gone()
                    override fun systemAwoke(e: SystemSleepEvent) = Unit
                })
            }
            if (d.isSupported(Desktop.Action.APP_EVENT_SCREEN_SLEEP)) {
                d.addAppEventListener(object : ScreenSleepListener {
                    override fun screenAboutToSleep(e: ScreenSleepEvent) = Ambient.gone()
                    override fun screenAwoke(e: ScreenSleepEvent) = Unit
                })
            }
        }
    }
}
