package com.kaiharimoto.mastertool

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import android.os.PowerManager

/**
 * Ai at work, kept alive out of sight (1.0.61, kai: "I want to be able to [switch apps] without
 * the conversation cutting off"). Android freezes a background app's process within seconds and
 * some phones (Xiaomi's among them) cut its network, so an answer being written died the moment
 * another app came up — "Unable to resolve host". While Ai works, this foreground service holds
 * the process at the foreground's standing, with a partial wake lock for a screen that goes off,
 * under an ongoing notification that says so. It stops the moment Ai does; nothing else runs it.
 */
class AiWorkService : Service() {
    private var lock: PowerManager.WakeLock? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == STOP) {
            // This stop alone (B537): one asked for before a new start would take that down before it is a foreground
            // service, and Android ends the app for it.
            stopSelf(startId)
            return START_NOT_STICKY
        }
        val title = intent?.getStringExtra(TITLE) ?: "Ai is working"
        val line = intent?.getStringExtra(LINE).orEmpty()
        val notice = notice(this, title, line, ongoing = true)
        val refused = runCatching {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                startForeground(WORKING, notice, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC)
            } else {
                startForeground(WORKING, notice)
            }
        }.isFailure
        // Refused (Android 15, past its day's hours), or over before it began: the work goes on as long as it is let.
        if (refused || !wanted) {
            stopSelf(startId)
            return START_NOT_STICKY
        }
        // The one before it may have ended since this was asked for, and said it was off.
        on = true
        // Held again once its time ran out (the red team, 2026-10): a run past half an hour kept the service and lost the
        // lock, so a screen that went off froze the answer all the same.
        if (lock?.isHeld != true) {
            lock = (lock ?: (getSystemService(Context.POWER_SERVICE) as PowerManager).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "neue:ai-work"))
                .apply { acquire(MAX_HOLD_MS) }
        }
        return START_NOT_STICKY
    }

    /** Android 15 limits a data-sync service's day; at its limit, it lets go rather than being stopped. */
    override fun onTimeout(startId: Int, fgsType: Int) {
        stopSelf()
    }

    override fun onDestroy() {
        runCatching { lock?.takeIf { it.isHeld }?.release() }
        lock = null
        // Stopped by the system (Android 15's timeout) as well as by Ai: the next start must be a foreground one,
        // or from the background it is refused and the answer runs without its service (the red team, 2026-10).
        on = false
        super.onDestroy()
    }

    companion object {
        private const val CHANNEL_WORKING = "ai-working"
        private const val CHANNEL_ANSWERED = "ai-answered"
        private const val WORKING = 7301
        private const val ANSWERED = 7302
        private const val CHANNEL_REMOTE = "remote"
        private const val REMOTE_BASE = 7400
        private const val TITLE = "title"
        private const val LINE = "line"
        private const val STOP = "stop"

        /** The longest a wake lock is held, whatever happens: a long answer with its tools. */
        private const val MAX_HOLD_MS = 30 * 60 * 1000L

        @Volatile
        private var on = false

        /** Whether anything is at work: what a service begun late asks, since [on] is what the last one to end left. */
        @Volatile
        private var wanted = false

        /** Whether the service was started and not yet stopped, for the emulator walk. */
        internal val isOn: Boolean get() = on

        /** Ai started or stopped working; started only from the foreground, which is where a person sends from. */
        fun set(context: Context, working: Boolean, title: String, line: String) {
            val app = context.applicationContext
            wanted = working
            if (working) {
                val intent = Intent(app, AiWorkService::class.java).putExtra(TITLE, title).putExtra(LINE, line)
                // Once it runs, a new line is an update to its notification; the first start must be a foreground one.
                runCatching {
                    if (on) app.startService(intent) else app.startForegroundService(intent)
                    on = true
                }
            } else if (on) {
                on = false
                runCatching { app.startService(Intent(app, AiWorkService::class.java).setAction(STOP)) }
                    .onFailure { runCatching { app.stopService(Intent(app, AiWorkService::class.java)) } }
            }
        }

        /** Ai answered while the app was out of sight. */
        fun answered(context: Context, title: String, line: String) {
            val app = context.applicationContext
            runCatching { manager(app).notify(ANSWERED, notice(app, title, line, ongoing = false)) }
        }

        /**
         * The paired desk's question or finished run (2026-12, `O.md` §10.1), one notification per [key] so a later word on
         * the same replaces it; its own channel, so the person can mute it alone.
         */
        fun remote(context: Context, key: String) {
            val app = context.applicationContext
            runCatching {
                // Only what kind of word it is, as the notification's own text (the red team on 680dbe9c): a private one's
                // public version redacts only when the person turned off sensitive content on the lock screen, which is on by
                // default. A question's title and a run's report name decks and cards: they are read in the app, unlocked.
                val words = if (key.startsWith("run:")) "A run finished" else "Your desk asks"
                manager(app).notify(remoteId(key), notice(app, words, "Open Your desk in Neue to read it.", ongoing = false, channel = CHANNEL_REMOTE))
            }
        }

        /** Each question and run its own notification for as long as the process lives: never two keys on one id. */
        private val remoteIds = HashMap<String, Int>()

        @Synchronized
        private fun remoteId(key: String): Int = remoteIds.getOrPut(key) { REMOTE_BASE + remoteIds.size }

        /** The "answered" notice goes once the app is back in sight. */
        fun seen(context: Context) {
            runCatching { manager(context.applicationContext).cancel(ANSWERED) }
        }

        private fun manager(context: Context) = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager

        private fun notice(context: Context, title: String, line: String, ongoing: Boolean, channel: String = if (ongoing) CHANNEL_WORKING else CHANNEL_ANSWERED): Notification {
            val m = manager(context)
            if (m.getNotificationChannel(channel) == null) {
                m.createNotificationChannel(
                    if (channel == CHANNEL_REMOTE) {
                        NotificationChannel(CHANNEL_REMOTE, "Your desk", NotificationManager.IMPORTANCE_DEFAULT)
                            .apply { description = "While this phone follows a run on your computer: a question it asks, and a run that finished." }
                    } else if (ongoing) {
                        NotificationChannel(CHANNEL_WORKING, "Ai at work", NotificationManager.IMPORTANCE_LOW)
                            .apply { description = "Shown while Ai answers with the app out of sight, so the answer is not cut off." }
                    } else {
                        NotificationChannel(CHANNEL_ANSWERED, "Ai answered", NotificationManager.IMPORTANCE_DEFAULT)
                            .apply { description = "When Ai finishes an answer while the app is out of sight." }
                    },
                )
            }
            val open = PendingIntent.getActivity(
                context,
                0,
                Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP),
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            )
            return Notification.Builder(context, channel)
                .setSmallIcon(R.drawable.ic_stat_ai)
                .setContentTitle(title)
                .setContentText(line)
                .setStyle(Notification.BigTextStyle().bigText(line))
                .setContentIntent(open)
                .setOngoing(ongoing)
                .setAutoCancel(!ongoing)
                .setOnlyAlertOnce(true)
                .setCategory(if (ongoing) Notification.CATEGORY_PROGRESS else Notification.CATEGORY_MESSAGE)
                .apply { if (ongoing && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) setForegroundServiceBehavior(Notification.FOREGROUND_SERVICE_IMMEDIATE) }
                .build()
        }
    }
}
