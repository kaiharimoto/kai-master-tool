package rs.neue.preview;

import android.app.Application;
import android.os.Build;
import java.io.File;
import java.io.FileOutputStream;
import java.io.PrintWriter;
import java.io.StringWriter;
import java.nio.charset.StandardCharsets;

/**
 * The preview's process, as the Kotlin APK's {@code MasterToolApplication}: an exception nothing caught is kept, once a
 * process, by a handler that captures only the file it writes. The trace goes to {@code last-crash.txt}, which the next
 * launch shows ({@link StartActivity}), and to the crash journal through Rust once the library is loaded; then the
 * system's own handler ends the process, as before. The handler never throws: each step is its own try.
 */
public final class PreviewApplication extends Application {

    /** The app's version, as the package says it, else {@code 0.0.0-dev} (Kotlin's). */
    static String version(Application app) {
        try {
            String name = app.getPackageManager().getPackageInfo(app.getPackageName(), 0).versionName;
            return name != null ? name : "0.0.0-dev";
        } catch (Exception e) {
            return "0.0.0-dev";
        }
    }

    /** What this app is called: the name on its icon, which the APK in the Kotlin one's place has another of. */
    static volatile String called = "Neue (Rust preview)";

    /** The app's version with a space before it; nothing until {@link #onCreate} has asked. */
    private static volatile String numbered = "";

    /**
     * The app's version and the device in a line ({@code Platform.systemLine()}). The log begins with it, and the crash journal
     * reads there which version it was that ended (B566).
     */
    static String systemLine() {
        return called + numbered + " \u00b7 Android " + Build.VERSION.RELEASE + " (API " + Build.VERSION.SDK_INT + ") \u00b7 "
                + Build.MANUFACTURER + " " + Build.MODEL;
    }

    /** {@code Throwable.stackTraceToString()}: the trace as {@code printStackTrace} writes it. */
    static String stackTrace(Throwable error) {
        StringWriter out = new StringWriter();
        error.printStackTrace(new PrintWriter(out, true));
        return out.toString();
    }

    /** {@code "${error::class.qualifiedName}: ${error.message.orEmpty()}"}. */
    static String headline(Throwable error) {
        String name = error.getClass().getCanonicalName();
        String message = error.getMessage();
        return (name != null ? name : error.getClass().getName()) + ": " + (message != null ? message : "");
    }

    static void write(File file, String text) throws java.io.IOException {
        try (FileOutputStream out = new FileOutputStream(file)) {
            out.write(text.getBytes(StandardCharsets.UTF_8));
        }
    }

    @Override
    public void onCreate() {
        super.onCreate();
        called = String.valueOf(getApplicationInfo().loadLabel(getPackageManager()));
        numbered = " " + version(this);
        final File crashFile = StartActivity.crashFile(this);
        final String system = systemLine();
        final Thread.UncaughtExceptionHandler previous = Thread.getDefaultUncaughtExceptionHandler();
        Thread.setDefaultUncaughtExceptionHandler((thread, error) -> {
            String trace = "";
            try {
                trace = stackTrace(error);
            } catch (Throwable ignored) {
                // The trace itself would not write: the rest is kept without it.
            }
            try {
                // Only into the preview's own folder once Rust has made and marked it: a folder made here would be
                // somebody else's to the data wall.
                File folder = crashFile.getParentFile();
                if (folder != null && folder.isDirectory()) {
                    write(crashFile, system + "\n\n" + trace);
                }
            } catch (Throwable ignored) {
                // A crash that cannot be kept is not kept.
            }
            try {
                if (Rust.loaded()) {
                    Rust.crashCaught(trace, thread.getName(), headline(error));
                }
            } catch (Throwable ignored) {
                // The journal is the library's; without it the file above is still shown.
            }
            if (previous != null) {
                previous.uncaughtException(thread, error);
            }
        });
    }
}
