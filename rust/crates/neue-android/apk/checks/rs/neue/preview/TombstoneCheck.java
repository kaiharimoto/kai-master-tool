package rs.neue.preview;

import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;

/**
 * Holds {@link Tombstone} on any JVM, with no Android and no library, so it is in neither APK nor Gradle's build. From
 * {@code rust/crates/neue-android}:
 *
 * <pre>
 * javac -d /tmp/checks apk/src/main/java/rs/neue/preview/Tombstone.java apk/checks/rs/neue/preview/TombstoneCheck.java
 * java -cp /tmp/checks rs.neue.preview.TombstoneCheck
 * </pre>
 *
 * The traces here are written field by field as {@code tombstone.proto} numbers them; the walk reads real ones.
 */
public final class TombstoneCheck {
    private TombstoneCheck() {}

    /** A message written field by field. */
    private static final class Message {
        private final ByteArrayOutputStream out = new ByteArrayOutputStream();

        private void varint(long value) {
            long left = value;
            while ((left & ~0x7fL) != 0) {
                out.write((int) ((left & 0x7f) | 0x80));
                left >>>= 7;
            }
            out.write((int) left);
        }

        Message number(int field, long value) {
            varint((long) field << 3);
            varint(value);
            return this;
        }

        Message bytes(int field, byte[] value) {
            varint(((long) field << 3) | 2);
            varint(value.length);
            out.write(value, 0, value.length);
            return this;
        }

        Message words(int field, String value) {
            return bytes(field, value.getBytes(StandardCharsets.UTF_8));
        }

        /** Fields this reader passes over: eight bytes and four of a fixed width. */
        Message fixed(int field) {
            varint(((long) field << 3) | 1);
            out.write(new byte[8], 0, 8);
            varint(((long) (field + 1) << 3) | 5);
            out.write(new byte[4], 0, 4);
            return this;
        }

        byte[] done() {
            return out.toByteArray();
        }
    }

    private static byte[] frame(long pc, String function, long offset, String file, String build) {
        return new Message().number(1, pc).number(2, 0x7f0000000000L + pc).number(3, -16).words(4, function).number(5, offset)
                .words(6, file).number(7, 4096).words(8, build).done();
    }

    private static byte[] thread(long id, String name, byte[]... frames) {
        Message thread = new Message().number(1, id).words(2, name).bytes(3, new byte[] {8, 1});
        for (byte[] frame : frames) {
            thread.bytes(4, frame);
        }
        return new Message().number(1, id).bytes(2, thread.done()).done();
    }

    private static byte[] tombstone(byte[] signal, String abort) {
        String apk = "/data/app/~~x==/base.apk!libneue_android.so";
        return new Message().number(1, 3).words(2, "a fingerprint").number(5, 4100).number(6, 4123).fixed(30)
                .bytes(10, signal).words(14, abort)
                .bytes(16, thread(4100, "rs.neue.preview", frame(1, "epoll_wait", 4, "libc.so", "")))
                .bytes(16, thread(4123, "android_main",
                        frame(0x5d2ee, "abort", 206, "/apex/lib64/bionic/libc.so", "aa"),
                        frame(0xcd1f70, "", 0, apk, "bb"),
                        frame(0xce0ee0, "<neue_android::shell::Shell>::after_events", 1024, apk, "bb")))
                .words(17, "a mapping").done();
    }

    private static void same(Object got, Object want) {
        if (!want.equals(got)) {
            throw new AssertionError("got:\n" + got + "\nwant:\n" + want);
        }
    }

    public static void main(String[] args) {
        byte[] abort = new Message().number(1, 6).words(2, "SIGABRT").number(3, -1).words(4, "SI_QUEUE").done();
        byte[] whole = tombstone(abort, "a message\nof two lines");
        same(Tombstone.read(whole).text(), "signal: SIGABRT\nabort message: a message of two lines\nthread: android_main\nbacktrace:\n"
                + "    #00 pc 000000000005d2ee  /apex/lib64/bionic/libc.so (abort+206) (BuildId: aa)\n"
                + "    #01 pc 0000000000cd1f70  /data/app/~~x==/base.apk!libneue_android.so (BuildId: bb)\n"
                + "    #02 pc 0000000000ce0ee0  /data/app/~~x==/base.apk!libneue_android.so"
                + " (<neue_android::shell::Shell>::after_events+1024) (BuildId: bb)\n");
        byte[] fault = new Message().number(1, 11).words(2, "SIGSEGV").number(3, 1).words(4, "SEGV_MAPERR").number(8, 1)
                .number(9, 0xdeadL).done();
        same(Tombstone.read(tombstone(fault, "")).said(), "SIGSEGV (SEGV_MAPERR) at 0xdead");
        // Cut anywhere, it says what came before the cut and never throws.
        int frames = 0;
        for (int length = 0; length < whole.length; length++) {
            byte[] cut = new byte[length];
            System.arraycopy(whole, 0, cut, 0, length);
            Tombstone read = Tombstone.read(cut);
            read.text();
            if (read.frames.size() < frames) {
                throw new AssertionError("fewer frames of more bytes at " + length);
            }
            frames = read.frames.size();
        }
        same(Tombstone.read(new byte[0]).empty(), true);
        same(Tombstone.read(new byte[] {-1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1}).empty(), true);
        System.out.println("Tombstone: a crash's signal and frames read, a cut one's too");
    }
}
