package rs.neue.preview;

import java.nio.charset.StandardCharsets;

/**
 * Holds {@link PictureKind} on any JVM, as {@link WholeCheck} does its own. From {@code rust/crates/neue-android}:
 *
 * <pre>
 * javac -d /tmp/checks apk/src/main/java/rs/neue/preview/PictureKind.java apk/checks/rs/neue/preview/PictureKindCheck.java
 * java -cp /tmp/checks rs.neue.preview.PictureKindCheck
 * </pre>
 */
public final class PictureKindCheck {
    private PictureKindCheck() {}

    private static void holds(boolean so, String what) {
        if (!so) {
            throw new AssertionError(what);
        }
    }

    /** The bytes of {@code words}, a letter a byte. */
    private static byte[] file(String words) {
        return words.getBytes(StandardCharsets.ISO_8859_1);
    }

    public static void main(String[] args) {
        for (String known : new String[] {"\u0089PNG\r\n\u001a\n....", "\u00ff\u00d8\u00ff\u00e0....", "RIFF\1\2\3\4WEBPVP8 "}) {
            holds(PictureKind.known(file(known)), "the app reads it itself: " + known);
        }
        String[] others = {"\0\0\0\u0018ftypheic....", "\0\0\0\u001cftypavif....", "GIF89a......", "BM..........", "RIFF\1\2\3\4WAVEfmt ", "RIFF", "\u0089P", "\u00ff", ""};
        for (String other : others) {
            holds(!PictureKind.known(file(other)), "Android is asked for it: " + other);
        }
        holds(PictureKind.sample(4096, 3072) == 1, "as it is");
        holds(PictureKind.sample(4097, 3) == 2, "a pixel over is halved");
        holds(PictureKind.sample(8192, 6144) == 2 && PictureKind.sample(6144, 16_384) == 4, "halved until it is small enough");
        holds(PictureKind.sample(Integer.MAX_VALUE, 1) > 0, "the largest there can be ends too");
        holds(PictureKind.named("IMG_0001.HEIC", "jpg").equals("IMG_0001.jpg"), "its ending goes");
        holds(PictureKind.named("lantern", "png").equals("lantern.png"), "one with none gets one");
        holds(PictureKind.named("Mr. Lantern at noon", "jpg").equals("Mr. Lantern at noon.jpg"), "a dot in the name stays");
        holds(PictureKind.named(".heic", "jpg").equals(".heic.jpg"), "a name that is all ending stays");
        System.out.println("PictureKindCheck: ok");
    }
}
