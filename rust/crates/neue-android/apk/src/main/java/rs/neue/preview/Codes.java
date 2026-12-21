package rs.neue.preview;

import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import com.google.zxing.BarcodeFormat;
import com.google.zxing.BinaryBitmap;
import com.google.zxing.DecodeHintType;
import com.google.zxing.LuminanceSource;
import com.google.zxing.RGBLuminanceSource;
import com.google.zxing.ReaderException;
import com.google.zxing.Result;
import com.google.zxing.common.GlobalHistogramBinarizer;
import com.google.zxing.common.HybridBinarizer;
import com.google.zxing.multi.qrcode.QRCodeMultiReader;
import com.google.zxing.qrcode.QRCodeReader;
import java.util.ArrayList;
import java.util.Collections;
import java.util.EnumMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;

/**
 * The QR codes in a picture, as the Kotlin app reads them (Neue's {@code QrReader.readAll}, and {@code qrIn} in
 * {@code Platform.android.kt}): a photo shrunk to at most 3,200 pixels a side first; then ZXing's multi reader, with
 * both of its binarizers and the picture inverted, for a screenshot of a split deck's grid that holds every part; then
 * the single reader, for a lone code at an angle the multi reader's finder misses. ZXing at Kotlin's own version.
 */
final class Codes {
    private Codes() {}

    private static final Map<DecodeHintType, Object> HINTS = new EnumMap<>(DecodeHintType.class);

    static {
        HINTS.put(DecodeHintType.TRY_HARDER, Boolean.TRUE);
        HINTS.put(DecodeHintType.POSSIBLE_FORMATS, Collections.singletonList(BarcodeFormat.QR_CODE));
    }

    /** Every code in the picture {@code bytes}; none when it is no picture or holds none. */
    static List<String> inPicture(byte[] bytes) {
        try {
            BitmapFactory.Options bounds = new BitmapFactory.Options();
            bounds.inJustDecodeBounds = true;
            BitmapFactory.decodeByteArray(bytes, 0, bytes.length, bounds);
            int sample = 1;
            while (Math.max(bounds.outWidth, bounds.outHeight) / sample > 3200) {
                sample *= 2;
            }
            BitmapFactory.Options options = new BitmapFactory.Options();
            options.inSampleSize = sample;
            Bitmap bitmap = BitmapFactory.decodeByteArray(bytes, 0, bytes.length, options);
            if (bitmap == null) {
                return Collections.emptyList();
            }
            int[] pixels = new int[bitmap.getWidth() * bitmap.getHeight()];
            bitmap.getPixels(pixels, 0, bitmap.getWidth(), 0, 0, bitmap.getWidth(), bitmap.getHeight());
            LuminanceSource source = new RGBLuminanceSource(bitmap.getWidth(), bitmap.getHeight(), pixels);
            bitmap.recycle();
            return readAll(source);
        } catch (Throwable t) {
            return Collections.emptyList();
        }
    }

    private static List<BinaryBitmap> ways(LuminanceSource pixels) {
        List<BinaryBitmap> ways = new ArrayList<>();
        ways.add(new BinaryBitmap(new HybridBinarizer(pixels)));
        ways.add(new BinaryBitmap(new GlobalHistogramBinarizer(pixels)));
        return ways;
    }

    /** {@code QrReader.readAll}. */
    static List<String> readAll(LuminanceSource source) {
        LinkedHashSet<String> found = new LinkedHashSet<>();
        for (LuminanceSource pixels : new LuminanceSource[] {source, source.invert()}) {
            for (BinaryBitmap bitmap : ways(pixels)) {
                try {
                    for (Result result : new QRCodeMultiReader().decodeMultiple(bitmap, HINTS)) {
                        found.add(result.getText());
                    }
                } catch (ReaderException ignored) {
                    // None found this way.
                }
            }
        }
        if (found.isEmpty()) {
            String one = read(source);
            if (one != null) {
                found.add(one);
            }
        }
        return new ArrayList<>(found);
    }

    /** {@code QrReader.read}: the one code in the picture, or none. */
    static String read(LuminanceSource source) {
        for (LuminanceSource pixels : new LuminanceSource[] {source, source.invert()}) {
            for (BinaryBitmap bitmap : ways(pixels)) {
                try {
                    return new QRCodeReader().decode(bitmap, HINTS).getText();
                } catch (ReaderException ignored) {
                    // Not found, or not read this way: the next way.
                }
            }
        }
        return null;
    }
}
