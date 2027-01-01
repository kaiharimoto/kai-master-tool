package rs.neue.preview;

import java.util.Locale;

/** What kind of picture some bytes are, by the bytes alone: a name and a type are another app's words. Nothing of Android's is in it. */
final class PictureKind {
    /** The longest side a picture of another kind is read at ({@code MAX_PICTURE_SIDE}). */
    static final int SIDE = 4096;

    private PictureKind() {}

    /** Whether the app itself reads {@code bytes}: a PNG, a JPEG or a WebP ({@code own_art::kind}). */
    static boolean known(byte[] bytes) {
        return starts(bytes, 0, 0x89, 'P', 'N', 'G')
                || starts(bytes, 0, 0xFF, 0xD8)
                || bytes.length > 12 && starts(bytes, 0, 'R', 'I', 'F', 'F') && starts(bytes, 8, 'W', 'E', 'B', 'P');
    }

    private static boolean starts(byte[] bytes, int at, int... with) {
        if (bytes.length < at + with.length) {
            return false;
        }
        for (int i = 0; i < with.length; i++) {
            if ((bytes[at + i] & 0xFF) != with[i]) {
                return false;
            }
        }
        return true;
    }

    /** By how much a picture so wide and high is made smaller as it is read: halved until its longest side is {@link #SIDE} at most. */
    static int sample(int width, int height) {
        int sample = 1;
        while (Math.max(width, height) / sample > SIDE) {
            sample *= 2;
        }
        return sample;
    }

    /** {@code name} with {@code ending} in the place of its own, or after it where it has none. */
    static String named(String name, String ending) {
        int dot = name.lastIndexOf('.');
        // What stands after the last dot of "Mr. Lantern" is no ending.
        boolean has = dot > 0 && name.length() - dot <= 6 && name.substring(dot + 1).toLowerCase(Locale.ROOT).matches("[a-z0-9]+");
        return (has ? name.substring(0, dot) : name) + "." + ending;
    }
}
