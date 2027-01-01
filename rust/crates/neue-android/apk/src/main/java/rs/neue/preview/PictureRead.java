package rs.neue.preview;

import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.ColorSpace;
import android.graphics.ImageDecoder;
import android.os.Build;
import androidx.annotation.RequiresApi;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;

/**
 * A picture as the app can read it: a PNG, a JPEG and a WebP as they came, and what Android alone reads (HEIC, AVIF, a GIF, a BMP)
 * made one of the first two by Android's own decoder, as Kotlin's app reads it (B1589). One that a phone held upright took stands
 * upright, which the JPEG made of it could not say any more.
 */
final class PictureRead {
    final String name;
    final byte[] bytes;
    /** How wide and high it is where Android read it; nothing where it stayed as it came. */
    final int width;
    final int height;

    private PictureRead(String name, byte[] bytes, int width, int height) {
        this.name = name;
        this.bytes = bytes;
        this.width = width;
        this.height = height;
    }

    /**
     * {@code bytes}, called {@code name}, as the app reads them. What is no picture of Android's either stays as it came, and is
     * refused in the app's own words. One this device cannot hold is thrown. Not for the main thread.
     */
    static PictureRead of(String name, byte[] bytes) {
        PictureRead as = new PictureRead(name, bytes, 0, 0);
        if (PictureKind.known(bytes)) {
            return as;
        }
        Bitmap bitmap;
        try {
            bitmap = Build.VERSION.SDK_INT >= 28 ? decoded(bytes) : before(bytes);
        } catch (IOException | RuntimeException e) {
            // A decoder that fails inside is no reason to close the app: the picture is refused like any other.
            return as;
        }
        if (bitmap == null) {
            return as;
        }
        try {
            boolean through = bitmap.hasAlpha();
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            if (!bitmap.compress(through ? Bitmap.CompressFormat.PNG : Bitmap.CompressFormat.JPEG, 95, out)) {
                return as;
            }
            return new PictureRead(PictureKind.named(name, through ? "png" : "jpg"), out.toByteArray(), bitmap.getWidth(), bitmap.getHeight());
        } finally {
            bitmap.recycle();
        }
    }

    /** Android 9 and later: the decoder that turns a picture as its file says it was held. Its size is known before any pixel. */
    @RequiresApi(28)
    private static Bitmap decoded(byte[] bytes) throws IOException {
        return ImageDecoder.decodeBitmap(ImageDecoder.createSource(ByteBuffer.wrap(bytes)), (decoder, info, source) -> {
            decoder.setTargetSampleSize(PictureKind.sample(info.getSize().getWidth(), info.getSize().getHeight()));
            // Its pixels are read again here, which a bitmap of the graphics card's does not let anybody do.
            decoder.setAllocator(ImageDecoder.ALLOCATOR_SOFTWARE);
            // A phone's photograph has more colours than a page has: they are made the page's.
            decoder.setTargetColorSpace(ColorSpace.get(ColorSpace.Named.SRGB));
        });
    }

    /** Android 8, which has no HEIC: a GIF and a BMP, neither of which says how it was held. */
    private static Bitmap before(byte[] bytes) {
        // Its size first, off its first bytes: a small file may say that it is as large as it likes.
        BitmapFactory.Options options = new BitmapFactory.Options();
        options.inJustDecodeBounds = true;
        BitmapFactory.decodeByteArray(bytes, 0, bytes.length, options);
        if (options.outWidth <= 0 || options.outHeight <= 0) {
            return null;
        }
        options.inJustDecodeBounds = false;
        options.inSampleSize = PictureKind.sample(options.outWidth, options.outHeight);
        options.inPreferredConfig = Bitmap.Config.ARGB_8888;
        options.inPreferredColorSpace = ColorSpace.get(ColorSpace.Named.SRGB);
        return BitmapFactory.decodeByteArray(bytes, 0, bytes.length, options);
    }

    /**
     * A picture the app has kept and cannot read: a talk's, as Kotlin's app kept what was pasted into it (B1592). None where Android
     * does not read it either, or has no room for it. Called on a thread of Rust's.
     */
    static byte[] kept(byte[] bytes) {
        try {
            PictureRead read = of("kept", bytes);
            if (read.bytes == bytes) {
                return null;
            }
            Say.line(NeueActivity.ASK, "a picture that was kept, " + read.said(bytes.length));
            return read.bytes;
        } catch (OutOfMemoryError e) {
            return null;
        }
    }

    /** What the log says of one Android read: never its name. */
    String said(int came) {
        String as = name.substring(name.lastIndexOf('.') + 1);
        return came + " bytes, read by Android: " + as + " " + width + "x" + height + ", " + bytes.length + " bytes";
    }
}
