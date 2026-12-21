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

    /** Android's certificate verifier made ready for the preview's one way out; whether it is. */
    static native boolean initNet(Context context);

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

    /** The codes read out of a picture or by the camera. */
    static native void codesRead(int ask, String[] texts);

    /** A debug build's walk asks for a crash, an export, a share or a request (src/panics.rs's numbers). */
    static native void provoke(int what);

    /** A crash waits to be shown: the builder must not start under it. */
    static native void hold(boolean hold);
}
