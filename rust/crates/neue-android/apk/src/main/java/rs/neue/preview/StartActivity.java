package rs.neue.preview;

import android.app.Activity;
import android.app.ActivityManager;
import android.app.ApplicationExitInfo;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.graphics.Color;
import android.os.Build;
import android.os.Bundle;
import android.os.Process;
import android.os.SystemClock;
import android.system.OsConstants;
import android.util.TypedValue;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.List;
import java.util.Locale;

/**
 * The preview's front door, and its crash screen (docs/rust/R5.md, R5.2). It loads nothing of Rust's and draws with the
 * platform's plain views and fixed colours, never the app's theme, its kit or Skia, so it stands when what crashed is
 * the Rust side or its drawing (Kotlin's {@code CrashReportScreen}, "deliberately theme-free").
 *
 * <ul>
 *   <li>A native crash Android reported since the last launch ({@code ApplicationExitInfo}, API 30 and up) is kept as
 *       the crash to show, with its signal and its frames from Android's own trace (API 31 and up, {@link Tombstone}), and
 *       left in the preview's folder for the journal to adopt. Below API 30 Android keeps no exit
 *       reasons, and a native crash is not seen: the next launch opens the builder.
 *   <li>A crash kept ({@code last-crash.txt}, by Rust's panic hook or Java's handler) is shown as a report ({@link CrashReport}): Share
 *       hands it to the system's share sheet, Continue clears it and opens the builder.
 *   <li>With nothing to show, the builder ({@link NeueActivity}) opens at once, with what the launch carried: the companion's shortcut, a
 *       deck file another app opened, the walk's extras.
 * </ul>
 */
public final class StartActivity extends Activity {
    static final String CRASH = "NeueCrash";

    /** The browser's way back after a sign-in ({@code ways.rs}): it brings the preview to the front, and is no file. */
    private static final String BACK = "signed-in";

    /** The id of the APK whose data the switch's build takes over ({@code neue_profile::KOTLIN_APK}). */
    private static final String KOTLINS = "com.kaiharimoto.mastertool";

    /**
     * Where Rust's data wall keeps the app's files: the preview's own folder, {@code files/neue-rs-preview}, which it makes and marks,
     * and {@code files} itself in the build that takes the Kotlin app's place.
     */
    static File folder(Context context) {
        File files = context.getFilesDir();
        return KOTLINS.equals(context.getPackageName()) ? files : new File(files, "neue-rs-preview");
    }

    /** Where a crash is kept for the next launch to show ({@code MasterToolApplication.CRASH_FILE}). */
    static File crashFile(Context context) {
        return new File(folder(context), "last-crash.txt");
    }

    /** Whether a crash waits to be shown. */
    static boolean pending(Context context) {
        return crashFile(context).isFile();
    }

    private static int dp(Context context, float dp) {
        return Math.round(TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, dp, context.getResources().getDisplayMetrics()));
    }

    static String read(File file) {
        try (InputStream in = new FileInputStream(file)) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buffer = new byte[8192];
            int n;
            while ((n = in.read(buffer)) > 0) {
                out.write(buffer, 0, n);
            }
            return new String(out.toByteArray(), StandardCharsets.UTF_8);
        } catch (Exception e) {
            return null;
        }
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        nativeExits(this);
        String trace = read(crashFile(this));
        if (trace == null) {
            openBuilder();
            return;
        }
        show(trace);
    }

    /** What opens the preview while a crash is shown waits for Continue; a tap on its icon changes nothing. */
    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        if (NeueActivity.companion(intent) || intent.getData() != null || intent.getExtras() != null) {
            setIntent(intent);
        }
    }

    /**
     * The builder, with whatever the launch carried: the companion's shortcut, a deck file another app opened with its
     * leave to read it, the walk's extras. A launch from the recent apps carries nothing: its intent is the one the task
     * began with, answered long ago.
     */
    private void openBuilder() {
        Intent builder = new Intent(this, NeueActivity.class);
        Intent from = getIntent();
        if (from != null && (from.getFlags() & Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) == 0) {
            if (NeueActivity.companion(from)) {
                builder.setAction(from.getAction());
            } else if (from.getData() != null && !BACK.equals(from.getData().getHost())) {
                builder.setAction(from.getAction());
                builder.setDataAndType(from.getData(), from.getType());
                builder.addFlags(from.getFlags() & Intent.FLAG_GRANT_READ_URI_PERMISSION);
            }
            if (from.getExtras() != null) {
                builder.putExtras(from.getExtras());
            }
        }
        startActivity(builder);
        finish();
        overridePendingTransition(0, 0);
    }

    /**
     * A native crash Android reported since the last look, kept as the crash to show and for the journal. The first
     * launch only marks where the reasons stand, so a crash of an earlier install is never shown as this one's.
     */
    static void nativeExits(Context context) {
        if (Build.VERSION.SDK_INT < 30) {
            Say.line(CRASH, "Android " + Build.VERSION.SDK_INT + " keeps no exit reasons (API 30 and up): a native crash is not seen");
            return;
        }
        try {
            ActivityManager manager = context.getSystemService(ActivityManager.class);
            SharedPreferences prefs = context.getSharedPreferences("neue.crash", MODE_PRIVATE);
            long seen = prefs.getLong("exitSeen", -1);
            List<ApplicationExitInfo> exits = manager.getHistoricalProcessExitReasons(null, 0, 16);
            long newest = Math.max(seen, 0);
            ApplicationExitInfo found = null;
            for (ApplicationExitInfo exit : exits) {
                newest = Math.max(newest, exit.getTimestamp());
                boolean fresh = seen >= 0 && exit.getTimestamp() > seen;
                if (fresh && exit.getReason() == ApplicationExitInfo.REASON_CRASH_NATIVE
                        && (found == null || exit.getTimestamp() > found.getTimestamp())) {
                    found = exit;
                }
            }
            takenOut(context, prefs, exits, seen);
            prefs.edit().putLong("exitSeen", newest).apply();
            Say.line(CRASH, "exit reasons read: " + exits.size() + (found == null ? ", no native crash since the last look" : ", a native crash"));
            if (found == null || !folder(context).isDirectory()) {
                return;
            }
            String description = found.getDescription() != null ? found.getDescription() : "";
            String traced = traced(manager, found);
            String said = "The app ended in native code at "
                    + new SimpleDateFormat("yyyy-MM-dd HH:mm:ss", Locale.ROOT).format(new Date(found.getTimestamp()))
                    + "\n\nreason: crash (native)\ndescription: " + description
                    + "\nprocess: " + found.getProcessName() + " (pid " + found.getPid() + ")"
                    + "\nstatus: " + found.getStatus()
                    + "\npss: " + found.getPss() + " kB, rss: " + found.getRss() + " kB\n" + traced;
            PreviewApplication.write(new File(folder(context), "native-exit.txt"), found.getTimestamp() + "\n" + description + "\n" + said);
            File crash = crashFile(context);
            if (!crash.isFile()) {
                PreviewApplication.write(crash, PreviewApplication.systemLine() + "\n\n" + said);
            }
            Say.line(CRASH, "a native crash kept to show: " + description);
        } catch (Throwable t) {
            Say.line(CRASH, "the exit reasons could not be read: " + t);
        }
    }

    /**
     * Whether Android ended the run before this one while nobody looked at it, which ends Ai's answer in the middle: told to Rust by when
     * that run began and ended. What the person ended themselves, or a crash did, is not it.
     */
    private static void takenOut(Context context, SharedPreferences prefs, List<ApplicationExitInfo> exits, long seen) {
        long began = prefs.getLong("began", 0);
        long now = System.currentTimeMillis() - (SystemClock.elapsedRealtime() - Process.getStartElapsedRealtime());
        prefs.edit().putLong("began", now).apply();
        for (ApplicationExitInfo exit : exits) {
            if (!context.getPackageName().equals(exit.getProcessName())) {
                continue;
            }
            // The newest of the app's own process, which is the run before this.
            if (began > 0 && seen >= 0 && exit.getTimestamp() > seen && exit.getTimestamp() >= began) {
                boolean away = exit.getImportance() > ActivityManager.RunningAppProcessInfo.IMPORTANCE_FOREGROUND;
                Say.line(CRASH, "the run before ended by reason " + exit.getReason() + (away ? ", out of sight" : ", in sight"));
                if (away && byTheSystem(exit)) {
                    Rust.takenOut(began, exit.getTimestamp());
                }
            }
            return;
        }
    }

    /**
     * The ends that are Android's own choice: for memory, for what an app uses, or as it freezes one. A phone that does not say it was
     * for memory gives the signal it killed by, and no other signal is Android's.
     */
    private static boolean byTheSystem(ApplicationExitInfo exit) {
        int reason = exit.getReason();
        return reason == ApplicationExitInfo.REASON_LOW_MEMORY
                || reason == ApplicationExitInfo.REASON_SIGNALED && exit.getStatus() == OsConstants.SIGKILL
                || reason == ApplicationExitInfo.REASON_EXCESSIVE_RESOURCE_USAGE || reason == ApplicationExitInfo.REASON_OTHER
                || reason == ApplicationExitInfo.REASON_FREEZER;
    }

    /** The most of a trace read: its threads' frames come before the memory maps and the logs. */
    private static final int TRACE_BYTES = 16 * 1024 * 1024;

    /**
     * What Android's own trace of the crash says ({@link Tombstone}), on API 31 and up; nothing below it, and nothing
     * where Android kept none. The trace is filed a moment after the process ends, and this may be the launch right after,
     * so a trace not there yet is asked for again for up to two seconds.
     */
    private static String traced(ActivityManager manager, ApplicationExitInfo exit) {
        if (Build.VERSION.SDK_INT < 31) {
            Say.line(CRASH, "Android " + Build.VERSION.SDK_INT + " hands over no trace of a native crash (API 31 and up)");
            return "";
        }
        String why = "Android kept no trace";
        for (int look = 0; look < 10; look++) {
            for (ApplicationExitInfo now : manager.getHistoricalProcessExitReasons(null, exit.getPid(), 4)) {
                if (now.getTimestamp() != exit.getTimestamp()) {
                    continue;
                }
                try (InputStream in = now.getTraceInputStream()) {
                    if (in == null) {
                        continue;
                    }
                    ByteArrayOutputStream out = new ByteArrayOutputStream();
                    byte[] buffer = new byte[65536];
                    int n;
                    while (out.size() < TRACE_BYTES && (n = in.read(buffer)) > 0) {
                        out.write(buffer, 0, n);
                    }
                    Tombstone read = Tombstone.read(out.toByteArray());
                    Say.line(CRASH, "Android's trace read: " + out.size() + " bytes, " + read.said() + ", " + read.frames.size() + " frames of " + read.thread);
                    if (!read.empty()) {
                        return read.text();
                    }
                    why = "Android's trace did not read";
                } catch (java.io.IOException e) {
                    why = "Android's trace could not be read: " + e;
                }
            }
            android.os.SystemClock.sleep(200);
        }
        Say.line(CRASH, why);
        return "";
    }

    private TextView words(String text, float sp, int colour) {
        TextView view = new TextView(this);
        view.setText(text);
        view.setTextSize(TypedValue.COMPLEX_UNIT_SP, sp);
        view.setTextColor(colour);
        return view;
    }

    /** The crash screen: a title, a line, Share and Continue, and the report to scroll and select. */
    private void show(String trace) {
        // What is shown is what is shared: never the trace itself, whose words can be the person's.
        String report = CrashReport.of(trace);
        LinearLayout page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        page.setBackgroundColor(Color.WHITE);
        int pad = dp(this, 24);
        page.setPadding(pad, pad, pad, pad);

        page.addView(words(PreviewApplication.called + " crashed last time it ran", 22, Color.BLACK));
        TextView line = words("This is all the report holds. Share it so it can be fixed, or continue.", 14, Color.argb(178, 0, 0, 0));
        line.setPadding(0, dp(this, 6), 0, dp(this, 16));
        page.addView(line);

        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        TextView share = words("SHARE REPORT", 16, Color.BLACK);
        TextView proceed = words("CONTINUE", 16, Color.BLACK);
        int ten = dp(this, 10);
        share.setPadding(ten, ten, ten, ten);
        proceed.setPadding(ten, ten, ten, ten);
        share.setOnClickListener(v -> share(report));
        proceed.setOnClickListener(v -> dismiss());
        row.addView(share);
        View gap = new View(this);
        row.addView(gap, new LinearLayout.LayoutParams(dp(this, 20), 1));
        row.addView(proceed);
        page.addView(row);

        ScrollView scroll = new ScrollView(this);
        TextView text = words(report, 11, Color.BLACK);
        text.setTextIsSelectable(true);
        scroll.addView(text);
        scroll.setPadding(0, dp(this, 12), 0, 0);
        page.addView(scroll, new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f));

        setContentView(between(this, page));
        String first = trace.contains("\n\n") ? trace.substring(trace.indexOf("\n\n") + 2) : trace;
        int end = first.indexOf('\n');
        Say.line(CRASH, "the crash screen shows: " + (end > 0 ? first.substring(0, end) : first));
        // Where its two words stand on the screen, for the walk to touch.
        row.post(() -> Say.line(CRASH, "the crash screen's places: share=" + place(share) + " continue=" + place(proceed)));
    }

    /**
     * {@code page} between the system's bars, which Android 15 and later lay over every window. Round it, for a view made to fit
     * them has its own padding taken for theirs: this page stood at the very edge of the screen.
     */
    static View between(Context context, View page) {
        FrameLayout room = new FrameLayout(context);
        room.setBackgroundColor(Color.WHITE);
        room.setFitsSystemWindows(true);
        if (Build.VERSION.SDK_INT >= 35) {
            // The clock stands on this white there, and was white itself.
            room.setSystemUiVisibility(View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR);
        }
        room.addView(page);
        return room;
    }

    private static String place(View view) {
        int[] at = new int[2];
        view.getLocationOnScreen(at);
        return at[0] + "," + at[1] + "," + (at[0] + view.getWidth()) + "," + (at[1] + view.getHeight());
    }

    private void share(String report) {
        Intent send = new Intent(Intent.ACTION_SEND);
        send.setType("text/plain");
        send.putExtra(Intent.EXTRA_TEXT, report);
        startActivity(Intent.createChooser(send, "Share crash report"));
        Say.line(CRASH, "the share sheet asked for, with the trace");
    }

    private void dismiss() {
        boolean gone = crashFile(this).delete();
        Say.line(CRASH, "dismissed: the crash " + (gone ? "cleared" : "could not be cleared") + "; the builder opens");
        openBuilder();
    }
}
