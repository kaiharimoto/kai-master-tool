package rs.neue.preview;

import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.ColorSpace;
import java.io.ByteArrayOutputStream;

/**
 * A picture that came in by a paste, a drop or the picker, as the app can read it: a PNG, a JPEG and a WebP as they came, and what
 * Android alone reads (HEIC, AVIF, a GIF, a BMP) made one of the first two by Android's own decoder, as Kotlin's app reads it (B1589).
 */
final class PictureRead {
    final String name;
    final byte[] bytes;

    private PictureRead(String name, byte[] bytes) {
        this.name = name;
        this.bytes = bytes;
    }

    /**
     * {@code bytes}, called {@code name}, as the app reads them. What is no picture of Android's either stays as it came, and is
     * refused in the app's own words. One this device cannot hold is thrown. Not for the main thread.
     */
    static PictureRead of(String name, byte[] bytes) {
        PictureRead as = new PictureRead(name, bytes);
        if (PictureKind.known(bytes)) {
            return as;
        }
        // Its size first, off its first bytes: a small file may say that it is as large as it likes.
        BitmapFactory.Options options = new BitmapFactory.Options();
        options.inJustDecodeBounds = true;
        BitmapFactory.decodeByteArray(bytes, 0, bytes.length, options);
        if (options.outWidth <= 0 || options.outHeight <= 0) {
            return as;
        }
        options.inJustDecodeBounds = false;
        options.inSampleSize = PictureKind.sample(options.outWidth, options.outHeight);
        options.inPreferredConfig = Bitmap.Config.ARGB_8888;
        // A phone's photograph has more colours than a page has: they are made the page's here.
        options.inPreferredColorSpace = ColorSpace.get(ColorSpace.Named.SRGB);
        Bitmap bitmap = BitmapFactory.decodeByteArray(bytes, 0, bytes.length, options);
        if (bitmap == null) {
            return as;
        }
        try {
            boolean through = bitmap.hasAlpha();
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            if (!bitmap.compress(through ? Bitmap.CompressFormat.PNG : Bitmap.CompressFormat.JPEG, 95, out)) {
                return as;
            }
            return new PictureRead(PictureKind.named(name, through ? "png" : "jpg"), out.toByteArray());
        } finally {
            bitmap.recycle();
        }
    }
}
