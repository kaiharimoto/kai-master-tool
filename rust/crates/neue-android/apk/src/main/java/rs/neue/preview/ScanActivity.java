package rs.neue.preview;

import android.Manifest;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.view.HapticFeedbackConstants;
import androidx.activity.ComponentActivity;
import androidx.activity.result.ActivityResultLauncher;
import androidx.activity.result.contract.ActivityResultContracts;
import androidx.core.content.ContextCompat;
import androidx.core.graphics.Insets;
import androidx.core.view.ViewCompat;
import androidx.core.view.WindowInsetsCompat;
import com.google.zxing.BarcodeFormat;
import com.google.zxing.BinaryBitmap;
import com.google.zxing.DecodeHintType;
import com.google.zxing.ReaderException;
import com.google.zxing.Result;
import com.google.zxing.multi.qrcode.QRCodeMultiReader;
import com.google.zxing.qrcode.QRCodeReader;
import com.journeyapps.barcodescanner.DecoratedBarcodeView;
import com.journeyapps.barcodescanner.Decoder;
import com.journeyapps.barcodescanner.DecoderFactory;
import java.util.ArrayList;
import java.util.Collections;
import java.util.EnumMap;
import java.util.List;
import java.util.Map;

/**
 * The camera, reading a deck's QR code and every part of a split one, as the Kotlin APK's {@code ScanActivity}: ZXing's
 * multi reader behind the embedded scanner's view reads every code in each frame, and the parts are collected by Rust's
 * {@code DeckQrParts} ({@link Rust#scanOffer}), counting "2 of 3" on the screen with a tick for each new part; the
 * joined code is returned once the last is in, a lone code at once. The camera is asked for the first time, once.
 * Nothing to press: the camera is swept across the grid. The parts read outlive a turn of the phone.
 */
public final class ScanActivity extends ComponentActivity {
    static final String TEXT = "text";
    static final String NO_CAMERA = "noCamera";
    private static final String SEEN = "seen";
    private static final String ASKED = "asked";
    private static final String PROMPT = "Hold the camera on the deck's QR code. A deck in several codes: move across them, in any order";
    static final String SCAN = "NeueScan";

    private DecoratedBarcodeView view;
    private final Handler main = new Handler(Looper.getMainLooper());
    private boolean done;
    /** The parts read before a turn recreated the activity. */
    private final ArrayList<String> seen = new ArrayList<>();
    /** Whether the camera has been asked for: once, or a refusal would be asked again as the dialog closes. */
    private boolean asked;

    private final ActivityResultLauncher<String> permission =
            registerForActivityResult(new ActivityResultContracts.RequestPermission(), granted -> {
                Say.line(SCAN, "the camera was " + (granted ? "granted" : "refused"));
                if (granted) {
                    view.resume();
                } else {
                    finishWith(null, true);
                }
            });

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        Rust.scanBegin();
        view = new DecoratedBarcodeView(this);
        view.setDecoderFactory(new MultiDecoderFactory(texts -> main.post(() -> onRead(texts))));
        view.setStatusText(PROMPT);
        // Edge to edge: the prompt stays clear of the system bars.
        ViewCompat.setOnApplyWindowInsetsListener(view, (v, insets) -> {
            Insets bars = insets.getInsets(WindowInsetsCompat.Type.systemBars() | WindowInsetsCompat.Type.displayCutout());
            v.setPadding(bars.left, bars.top, bars.right, bars.bottom);
            return insets;
        });
        setContentView(view);
        // The decoder runs on the scanner's own thread and posts what it finds here.
        view.decodeContinuous(result -> {});
        if (savedInstanceState != null) {
            ArrayList<String> restored = savedInstanceState.getStringArrayList(SEEN);
            if (restored != null) {
                onRead(restored);
            }
            asked = savedInstanceState.getBoolean(ASKED);
        }
        Say.line(SCAN, "the scanner opened");
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (done) {
            return;
        }
        if (ContextCompat.checkSelfPermission(this, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) {
            Say.line(SCAN, "the camera is held: the preview runs");
            view.resume();
        } else if (!asked) {
            asked = true;
            Say.line(SCAN, "the camera is asked for");
            permission.launch(Manifest.permission.CAMERA);
        }
    }

    @Override
    protected void onPause() {
        super.onPause();
        // Known by this on every Android: 16 closes an activity at Back and calls nothing of it first.
        if (isFinishing() && !done) {
            Say.line(SCAN, "Back: the scanner closes with nothing read");
        }
        view.pause();
    }

    @Override
    protected void onSaveInstanceState(Bundle outState) {
        super.onSaveInstanceState(outState);
        outState.putStringArrayList(SEEN, new ArrayList<>(seen));
        outState.putBoolean(ASKED, asked);
    }

    private void onRead(List<String> texts) {
        if (done) {
            return;
        }
        for (String text : texts) {
            String said = Rust.scanOffer(text);
            if (said.startsWith("whole\n")) {
                finishWith(said.substring("whole\n".length()), false);
                return;
            }
            String[] part = said.split(" ");
            if (part.length == 4 && "1".equals(part[3])) {
                if ("1".equals(part[1])) {
                    seen.clear();
                }
                seen.add(text);
                view.performHapticFeedback(HapticFeedbackConstants.CONTEXT_CLICK);
                view.setStatusText(part[1] + " of " + part[2] + " codes read. Keep the camera moving across them");
            }
        }
    }

    private void finishWith(String text, boolean noCamera) {
        if (done) {
            return;
        }
        done = true;
        Intent result = new Intent().putExtra(TEXT, text).putExtra(NO_CAMERA, noCamera);
        setResult(text != null ? RESULT_OK : RESULT_CANCELED, result);
        finish();
    }

    /** What the decoder found in a frame. */
    interface Found {
        void found(List<String> texts);
    }

    /**
     * Every code in a frame (ZXing's multi reader), handed over; then, for a lone code at an angle the multi reader's
     * finder misses, the ordinary reader. It returns nothing to the view: the collecting is this activity's. Each frame
     * analysed is counted, and said now and then.
     */
    private static final class MultiDecoderFactory implements DecoderFactory {
        private final Found found;
        private int frames;

        MultiDecoderFactory(Found found) {
            this.found = found;
        }

        @Override
        public Decoder createDecoder(Map<DecodeHintType, ?> baseHints) {
            Map<DecodeHintType, Object> hints = new EnumMap<>(DecodeHintType.class);
            hints.putAll(baseHints);
            hints.put(DecodeHintType.POSSIBLE_FORMATS, Collections.singletonList(BarcodeFormat.QR_CODE));
            return new Decoder(new QRCodeReader()) {
                @Override
                public Result decode(BinaryBitmap bitmap) {
                    List<String> texts = new ArrayList<>();
                    try {
                        for (Result result : new QRCodeMultiReader().decodeMultiple(bitmap, hints)) {
                            texts.add(result.getText());
                        }
                    } catch (ReaderException ignored) {
                        // None in this frame this way.
                    }
                    if (texts.isEmpty()) {
                        try {
                            texts.add(new QRCodeReader().decode(bitmap, hints).getText());
                        } catch (ReaderException ignored) {
                            // None in this frame.
                        }
                    }
                    frames++;
                    if (frames == 1 || frames % 20 == 0 || !texts.isEmpty()) {
                        Say.line(SCAN, "frame " + frames + " analysed: " + texts.size() + " codes in it");
                    }
                    if (!texts.isEmpty()) {
                        found.found(texts);
                    }
                    return null;
                }
            };
        }
    }
}
