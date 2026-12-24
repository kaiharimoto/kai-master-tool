package rs.neue.preview;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;

/** A file read whole, up to a limit: another app hands over what it likes, and says of its size what it likes. */
final class Whole {
    private Whole() {}

    /** All that {@code in} holds; null where that is more than {@code most} bytes, or than this device can hold. */
    static byte[] read(InputStream in, long most) throws IOException {
        try {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buffer = new byte[65536];
            int n;
            while ((n = in.read(buffer)) > 0) {
                if (out.size() + (long) n > most) {
                    return null;
                }
                out.write(buffer, 0, n);
            }
            return out.toByteArray();
        } catch (OutOfMemoryError e) {
            return null;
        }
    }
}
