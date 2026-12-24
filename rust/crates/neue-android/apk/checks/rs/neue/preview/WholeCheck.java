package rs.neue.preview;

import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.InputStream;

/**
 * Holds {@link Whole} on any JVM, as {@link TombstoneCheck} does its own. From {@code rust/crates/neue-android}:
 *
 * <pre>
 * javac -d /tmp/checks apk/src/main/java/rs/neue/preview/Whole.java apk/checks/rs/neue/preview/WholeCheck.java
 * java -cp /tmp/checks rs.neue.preview.WholeCheck
 * </pre>
 */
public final class WholeCheck {
    private WholeCheck() {}

    /** One that never ends, and counts what was taken of it. */
    private static final class Endless extends InputStream {
        private long taken;

        @Override
        public int read() {
            taken++;
            return 'x';
        }

        @Override
        public int read(byte[] into, int from, int length) {
            taken += length;
            return length;
        }
    }

    private static void holds(boolean so, String what) {
        if (!so) {
            throw new AssertionError(what);
        }
    }

    public static void main(String[] args) throws IOException {
        byte[] deck = new byte[200_000];
        deck[199_999] = 7;
        byte[] read = Whole.read(new ByteArrayInputStream(deck), 200_000);
        holds(read != null && read.length == 200_000 && read[199_999] == 7, "a file as large as may be is whole");
        holds(Whole.read(new ByteArrayInputStream(deck), 199_999) == null, "one byte more is not read");
        holds(Whole.read(new ByteArrayInputStream(new byte[0]), 0).length == 0, "an empty file is empty");
        Endless endless = new Endless();
        holds(Whole.read(endless, 1_000_000) == null, "one with no end is let go of");
        holds(endless.taken < 1_200_000, "and no more of it is taken than may be: " + endless.taken);
        System.out.println("WholeCheck: ok");
    }
}
