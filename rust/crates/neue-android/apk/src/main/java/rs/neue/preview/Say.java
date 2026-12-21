package rs.neue.preview;

import android.os.SystemClock;
import android.util.Log;
import java.util.concurrent.atomic.AtomicLong;

/**
 * The Java layer's lines in the device's log, in the shape Rust's are ({@code src/log.rs}: {@code #<n> +<ms>ms
 * <words>}) so the walk reads both alike. Java numbers its own lines: the walk reads a Java tag's lines from a log it
 * cleared first.
 */
final class Say {
    private static final AtomicLong SEQUENCE = new AtomicLong();
    private static final long BEGAN = SystemClock.elapsedRealtime();

    private Say() {}

    static void line(String tag, String words) {
        long n = SEQUENCE.incrementAndGet();
        long ms = SystemClock.elapsedRealtime() - BEGAN;
        Log.i(tag, "#" + n + " +" + ms + "ms " + words.replace('\0', '\u2400'));
    }
}
