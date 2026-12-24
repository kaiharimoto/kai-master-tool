package rs.neue.preview;

import android.content.Context;

/**
 * The Rust library's doors for the Java layer (docs/rust/R5.md, R5.2), each a native function of
 * {@code src/platform.rs}. The library is loaded by {@link NeueActivity}; until it is, nothing here is called but
 * through {@link #loaded()}, so the crash screen ({@link StartActivity}) never needs it.
 */
final class Rust {
    private static volatile boolean loaded;

    private Rust() {}

    /** The library is loaded: its natives answer. */
    static void loadedNow() {
        loaded = true;
    }

    static boolean loaded() {
        return loaded;
    }

    /** The app's version and the device in a line, for every crash after. */
    static native void started(String version, String system);

    /** Who shuts the person's keys away ({@link Keys}), for Rust to ask on any thread. */
    static native void keys(Class<?> keys);

    /** Whether the walk may read what the device's log says of the page and the keys: a debug build alone. */
    static native void watched(boolean debuggable);

    /** Android's certificate verifier made ready for the preview's one way out; whether it is. */
    static native boolean initNet(Context context);

    /** What Rust's threads ask of the system and wait for. */
    static native void places(Places places);

    /** The phone's keys for the remote, which Rust calls by this class: a thread of its own finds no class of the app's. */
    static native void phoneKeys(Class<?> keys, Context context);

    /** How the owner answered an approval's prompt ({@link PhoneKeys}'s numbers), with the signature of a yes. */
    static native void approved(long ask, int outcome, String words, byte[] signature);

    /** An exception nothing caught, kept in the crash journal. */
    static native void crashCaught(String trace, String thread, String headline);

    /** A camera's scan begins, with no part read. */
    static native void scanBegin();

    /**
     * A code the camera met, offered to the scan's parts ({@code DeckQrParts.offer}): {@code whole}, a line end and the
     * whole code; or {@code part <have> <of> <new>}.
     */
    static native String scanOffer(String text);

    /** How an ask of Rust's ended ({@code NeueActivity.ask}'s numbers), with a document's name and words. */
    static native void answered(int ask, int outcome, String name, String text);

    /** The most a file may hold that is a picture, or else a deck, in bytes ({@code src/limits.rs}). */
    static native long most(boolean picture);

    /** The codes read out of a picture or by the camera. */
    static native void codesRead(int ask, String[] texts);

    /** A file the person chose, or the picture on the clipboard ({@code NeueActivity.ask}'s numbers). */
    static native void picked(int ask, String name, byte[] bytes);

    /** Whether the launcher can pin a shortcut ({@code isRequestPinShortcutSupported}). */
    static native void pinnable(boolean supported);

    /** How large the system asks for words to be ({@code Configuration.fontScale}), and what the device is called. */
    static native void device(float fontScale, String name);

    /** The companion's shortcut was pressed. */
    static native void companion();

    /** Whether the person removed the system's animations ({@code ANIMATOR_DURATION_SCALE} of nought). */
    static native void still(boolean still);

    /** Whether anything that reads the screen is on ({@code AccessibilityManager.isEnabled}): TalkBack, a switch. */
    static native void reading(boolean on);

    /** How the screen may turn before the settings are read ({@code applyOrientation(null)}): the device's own way. */
    static native String firstWay(float smallestWidthDp);

    /** The sensors listen anew ({@link Tilt}). */
    static native void tiltBegins();

    /** A device-to-world rotation, the screen's quarter turns and the reading's time in nanoseconds. */
    static native void turned(float[] matrix, int turns, long nanos);

    /** Gravity in the device's axes, the screen's quarter turns and the reading's time in nanoseconds. */
    static native void tipped(float x, float y, float z, int turns, long nanos);

    /** The sensors let go of. */
    static native void tiltEnds();

    /** A debug build's walk asks for a crash, an export, a share or a request (src/panics.rs's numbers). */
    static native void provoke(int what);

    /** A crash waits to be shown: the builder must not start under it. */
    static native void hold(boolean hold);
}
