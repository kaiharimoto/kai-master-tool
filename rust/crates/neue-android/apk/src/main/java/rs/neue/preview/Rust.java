package rs.neue.preview;

import android.content.Context;
import android.view.View;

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

    /** Who reads a picture the app has kept and cannot read ({@link PictureRead#kept}), for Rust to ask on any thread. */
    static native void pictures(Class<?> pictures);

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

    /**
     * The document {@code id} of the data folder lent to the Files app, or what is {@code inside} it: a line each, {@code
     * folder|file <size> <changed> <id>}; null when it is not there or may not be seen. {@code files} is the app's own folder.
     */
    static native String lent(String files, String id, boolean inside);

    /** A file of it opened to be read, as a descriptor to adopt; -1 when it is not there, or may not be seen, or written. */
    static native int lentOpen(String files, String id, String mode);

    /** Whether one document of it is somewhere under another. */
    static native boolean lentUnder(String parent, String child);

    /** An exception nothing caught, kept in the crash journal. */
    static native void crashCaught(String trace, String thread, String headline);

    /** A camera's scan begins, with no part read. */
    static native void scanBegin();

    /**
     * A code the camera met, offered to the scan's parts ({@code DeckQrParts.offer}): {@code whole}, a line end and the
     * whole code; or {@code part <have> <of> <new>}.
     */
    static native String scanOffer(String text);

    /** The words of a deck file, whichever encoding it was saved in ({@code DeckFile.text}). */
    static native String words(byte[] bytes);

    /** How an ask of Rust's ended ({@code NeueActivity.ask}'s numbers), with a document's name and words. */
    static native void answered(int ask, int outcome, String name, String text);

    /**
     * What the text input beside the page holds, and what of it is chosen and still being made: made from the telling {@code telling},
     * and heard after the finger that came at {@code after} ({@code src/typing.rs}).
     */
    static native void wrote(long telling, String text, int from, int to, int making, int made, long after);

    /** The most the file an ask of {@code NeueActivity}'s brings may hold, in bytes ({@code src/limits.rs}). */
    static native long most(int ask);

    /** The codes read out of a picture or by the camera. */
    static native void codesRead(int ask, String[] texts);

    /**
     * The address of the picture that a browser's {@code html} or {@code text} names ({@code droppedLink}), which the app is told is
     * being fetched; null where neither names one.
     */
    static native String pictureAt(String html, String text);

    /** What is at a picture's address ({@code fetchPicture}), waited for; null where nothing came. */
    static native byte[] fetched(String address);

    /** A file the person chose, or the picture on the clipboard ({@code NeueActivity.ask}'s numbers). */
    static native void picked(int ask, String name, byte[] bytes);

    /** Whether the launcher can pin a shortcut ({@code isRequestPinShortcutSupported}). */
    static native void pinnable(boolean supported);

    /** How large the system asks for words to be ({@code Configuration.fontScale}), and what the device is called. */
    static native void device(float fontScale, String name);

    /** Android ended the run before this one while it was out of sight: when that run began, and when it ended. */
    static native void takenOut(long began, long ended);

    /** Whether the phone has a recogniser ({@link Hearing}). */
    static native void recognises(boolean there);

    /** What listening or reading {@code number} came to ({@code src/voice.rs}'s {@code told}). */
    static native void heard(long number, int kind, float value, String words);

    /** What a thing asked for a take came to ({@link Takes}; {@code neue-takes/src/phone.rs}'s {@code told}). */
    static native void takes(long number, int kind, int value, String words);

    /** A camera's picture, a JPEG: the first {@code length} of {@code bytes}; {@code taken} by the camera's own clock, in ns. */
    static native void picture(long number, byte[] bytes, int length, long taken);

    /** A piece of a microphone's sound: the first {@code count} of {@code samples}. */
    static native void samples(long number, short[] samples, int count);

    /**
     * What is next of a video, written into {@code into}: -1 a picture, its Y, then its U, then its V; -2 its end; -3 it is not
     * wanted any more; 0 nothing yet; else so many bytes of its sound. It waits a tenth of a second at the most.
     */
    static native int nextOfVideo(long number, byte[] into);

    /** The companion's shortcut was pressed. */
    static native void companion();

    /** Whether the person removed the system's animations ({@code ANIMATOR_DURATION_SCALE} of nought). */
    static native void still(boolean still);

    /** Android wants memory back, by {@code ComponentCallbacks2}'s level. */
    static native void trim(int level);

    /**
     * Whether anything that reads the screen is on ({@code AccessibilityManager.isEnabled}): TalkBack, a switch, a keeper of passwords; and
     * whether one of them speaks, shows braille or has the finger explore, so that a person listens.
     */
    static native void reading(boolean on, boolean speaks);

    /**
     * AccessKit's adapter put on {@code page}, from inside a call of Java's: a thread of Rust's own finds only the system's classes, and
     * the adapter needs one of the APK's.
     */
    static native void reads(View page);

    /** How many stops Rust's thread has done with: asked before the next is handed on. */
    static native long stops();

    /** Waits until Rust's thread has done with one more stop than {@code before}, and kept what it keeps ({@code src/stops.rs}). */
    static native void kept(long before);

    /** The device is on a network, another than before or the first. */
    static native void network();

    /** How large the display is, in pixels: the most a window may have, and its panel as it is held; and its dots an inch. */
    static native void size(int wide, int tall, int panelWide, int panelTall, int dpi);

    /** How the screen may turn before the settings are read ({@code applyOrientation(null)}): the device's own way. */
    static native String firstWay();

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
