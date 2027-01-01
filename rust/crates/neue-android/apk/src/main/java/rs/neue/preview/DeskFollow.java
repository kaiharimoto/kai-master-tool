package rs.neue.preview;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.os.Build;
import android.os.IBinder;
import android.os.PowerManager;
import android.util.Log;

/**
 * The paired desk followed while the app is out of sight ({@code AiWorkService.kt}, its part for the remote): a foreground
 * service that keeps the process and its line alive (and a sign-in's while the browser is up, and Ai's while it answers), with a partial wake lock for a screen that goes off, under a notification
 * that says so; and a notification when the desk asks something or a run of its ends. It stops the moment nothing is
 * followed. What each says is Rust's ({@code src/remote.rs}), which starts and stops it.
 */
public final class DeskFollow extends Service {
    private static final String LOG = "NeueRemote";
    /** Kotlin's {@code CHANNEL_WORKING}, so that somebody who turned it off has it off still. */
    private static final String CHANNEL_FOLLOWING = "ai-working";
    private static final String CHANNEL_REMOTE = "remote";
    private static final int FOLLOWING = 7301;
    private static final int REMOTE = 7400;
    private static final String CHANNEL_ANSWERED = "ai-answered";
    private static final int ANSWERED = 7302;
    private static final String TITLE = "title";
    private static final String LINE = "line";
    private static final String STOP = "stop";

    /** The longest a wake lock is held, whatever happens. */
    private static final long MAX_HOLD_MS = 30 * 60 * 1000L;

    /** Whether the service was started and not yet stopped. */
    private static boolean on;

    /** How often it was asked for, and how often it had been when this service last heard. */
    private static volatile int asked;
    /** It shows its notification, as every start of it must before it may be stopped. */
    private static volatile boolean running;
    private int seen;

    private PowerManager.WakeLock lock;

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        seen = asked;
        if (intent == null || STOP.equals(intent.getAction())) {
            // Only what was started until now: a start asked for since stands, and is owed its notification.
            stopSelf(startId);
            return START_NOT_STICKY;
        }
        Notification notice =
                made(this, intent.getStringExtra(TITLE), intent.getStringExtra(LINE), CHANNEL_FOLLOWING);
        try {
            if (Build.VERSION.SDK_INT >= 29) {
                startForeground(FOLLOWING, notice, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC);
            } else {
                startForeground(FOLLOWING, notice);
            }
        } catch (RuntimeException e) {
            // Refused by the system (from the background, or past its day's hours): the line lasts as long as it is let.
            Say.line(LOG, "nothing holds the app alive out of sight: refused: " + e);
            stopSelf(startId);
            return START_NOT_STICKY;
        }
        running = true;
        if (lock == null) {
            PowerManager power = getSystemService(PowerManager.class);
            lock = power.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "neue:desk");
            lock.setReferenceCounted(false);
        }
        // Its time begins again at every ask, so a run longer than it is never without it.
        lock.acquire(MAX_HOLD_MS);
        // Let go of before it had begun: only now, its notification shown, may it go.
        synchronized (DeskFollow.class) {
            if (!on) {
                stopSelf(startId);
            }
        }
        return START_NOT_STICKY;
    }

    /** Android 15 limits such a service's day; at its limit, it lets go rather than being stopped. */
    @Override
    public void onTimeout(int startId, int fgsType) {
        Say.line(LOG, "nothing holds the app alive out of sight any more: its hours of a day are over");
        stopSelf();
    }

    @Override
    public void onDestroy() {
        if (lock != null && lock.isHeld()) {
            lock.release();
        }
        lock = null;
        // Stopped by the system as well as by the app: the next start must be a foreground one. One asked for since this last
        // heard is another service's, which begins as this one goes.
        synchronized (DeskFollow.class) {
            if (seen == asked) {
                on = false;
            }
        }
        running = false;
        super.onDestroy();
    }

    /** The desk is followed from now on, said as {@code title} and {@code line}: begun only from the foreground. */
    static synchronized void follow(Context context, String title, String line) {
        Intent intent = new Intent(context, DeskFollow.class).putExtra(TITLE, title).putExtra(LINE, line);
        // Counted and wanted first: the service may hear of it before this returns.
        asked++;
        boolean first = !on;
        on = true;
        try {
            // Once it runs, new words are an update to its notification; the first start must be a foreground one.
            if (!first) {
                context.startService(intent);
            } else {
                context.startForegroundService(intent);
            }
        } catch (RuntimeException e) {
            asked--;
            on = !first;
            Say.line(LOG, "nothing holds the app alive out of sight: not begun: " + e);
        }
    }

    /** Nothing is followed any more. */
    static synchronized void letGo(Context context) {
        if (!on) {
            return;
        }
        on = false;
        Intent intent = new Intent(context, DeskFollow.class);
        try {
            context.startService(new Intent(intent).setAction(STOP));
        } catch (RuntimeException e) {
            // Refused: it stops itself where it has yet to begin, and is stopped where it runs.
            Log.w(LOG, "the service was not told to stop: " + e);
            if (running) {
                context.stopService(intent);
            }
        }
    }

    /** One notification a {@code key}, so a later word on the same takes its place. */
    static void notice(Context context, String key, String title, String line) {
        try {
            manager(context).notify(key, REMOTE, made(context, title, line, CHANNEL_REMOTE));
        } catch (RuntimeException e) {
            Log.w(LOG, "a notice was not shown: " + e);
        }
    }

    /** Ai answered while the app was out of sight ({@code AiWorkService.answered}). */
    static void answered(Context context, String title, String line) {
        try {
            manager(context).notify(ANSWERED, made(context, title, line, CHANNEL_ANSWERED));
        } catch (RuntimeException e) {
            Log.w(LOG, "that Ai answered was not shown: " + e);
        }
    }

    /** Whether a notification of this app's would be seen, and the one that Ai answered. */
    static boolean shown(Context context) {
        NotificationManager manager = manager(context);
        NotificationChannel answered = manager.getNotificationChannel(CHANNEL_ANSWERED);
        return manager.areNotificationsEnabled()
                && (answered == null || answered.getImportance() != NotificationManager.IMPORTANCE_NONE);
    }

    /** It goes once the app is looked at again. */
    static void seen(Context context) {
        manager(context).cancel(ANSWERED);
    }

    private static NotificationManager manager(Context context) {
        return context.getSystemService(NotificationManager.class);
    }

    private static Notification made(Context context, String title, String line, String channel) {
        boolean following = CHANNEL_FOLLOWING.equals(channel);
        NotificationManager manager = manager(context);
        // Made each time: one that is there takes the words, which the Kotlin app may have had others for, and keeps what the person set.
        boolean answered = CHANNEL_ANSWERED.equals(channel);
        String name = following ? "Out of sight" : answered ? "Ai answered" : "Your desk";
        NotificationChannel made = new NotificationChannel(
                channel, name, following ? NotificationManager.IMPORTANCE_LOW : NotificationManager.IMPORTANCE_DEFAULT);
        made.setDescription(following
                ? "Shown while Ai works, a run on your computer is followed or a sign-in is waited for, with the app out of sight."
                : answered
                        ? "When Ai finishes an answer while the app is out of sight."
                        : "While this phone follows a run on your computer: a question it asks, and a run that finished.");
        manager.createNotificationChannel(made);
        Intent front = new Intent(context, StartActivity.class)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_SINGLE_TOP);
        PendingIntent open = PendingIntent.getActivity(
                context, 0, front, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        Notification.Builder notice = new Notification.Builder(context, channel)
                .setSmallIcon(R.drawable.ic_stat_ai)
                .setContentTitle(title)
                .setContentText(line)
                .setStyle(new Notification.BigTextStyle().bigText(line))
                .setContentIntent(open)
                .setOngoing(following)
                .setAutoCancel(!following)
                .setOnlyAlertOnce(true)
                .setCategory(following ? Notification.CATEGORY_PROGRESS : Notification.CATEGORY_MESSAGE);
        if (following && Build.VERSION.SDK_INT >= 31) {
            notice.setForegroundServiceBehavior(Notification.FOREGROUND_SERVICE_IMMEDIATE);
        }
        return notice.build();
    }
}
