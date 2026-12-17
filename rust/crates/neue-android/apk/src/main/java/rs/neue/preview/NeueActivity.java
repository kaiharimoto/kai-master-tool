package rs.neue.preview;

import android.content.res.AssetManager;
import android.os.Bundle;
import android.util.Log;
import android.view.KeyEvent;
import android.view.View;
import androidx.core.graphics.Insets;
import androidx.core.view.WindowCompat;
import androidx.core.view.WindowInsetsCompat;
import com.google.androidgamesdk.GameActivity;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;

/**
 * The preview's one activity: GameActivity, which loads the Rust library the manifest names and runs its
 * {@code android_main} on a thread of its own, with the little Rust cannot reach alone (docs/rust/R5.md):
 *
 * <ul>
 *   <li>The window laid out edge to edge, so a point on the screen is the same point in the window, and the system
 *       bars' insets handed to Rust, which keeps the page clear of them.
 *   <li>Back handed to Rust only while it has something to close ({@code BackChain}); otherwise the system's own back,
 *       as Kotlin's {@code MainActivity} enables its callback only then.
 *   <li>The soft keyboard's coming and going, which GameActivity sees and android-activity does not pass on.
 *   <li>The walk's seed: with {@code --ez neue.seed true}, the debug APK's made-up scene copied into the app's own
 *       files, outside the preview's data folder, for Rust to put into its store.
 * </ul>
 *
 * <p>The native functions take and give primitives only.
 */
public final class NeueActivity extends GameActivity {
    static {
        // Loaded before GameActivity loads it, so the natives below answer from the first key and inset.
        System.loadLibrary("neue_android");
    }

    private static native boolean wantsBack();

    private static native void insetsChanged(int left, int top, int right, int bottom, int ime);

    private static native void keyboardShown(boolean shown);

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        WindowCompat.setDecorFitsSystemWindows(getWindow(), false);
        if (getIntent() != null && getIntent().getBooleanExtra("neue.seed", false)) {
            seedScene();
        }
        super.onCreate(savedInstanceState);
    }

    /** The made-up scene from the debug APK's assets into files/seed, which Rust reads once and takes away. */
    private void seedScene() {
        try {
            copy(getAssets(), "scene", new File(getFilesDir(), "seed"));
        } catch (IOException e) {
            Log.w("NeueStart", "the scene was not copied: " + e);
        }
    }

    private static void copy(AssetManager assets, String from, File to) throws IOException {
        String[] names = assets.list(from);
        if (names == null || names.length == 0) {
            try (InputStream in = assets.open(from); OutputStream out = new FileOutputStream(to)) {
                byte[] buffer = new byte[8192];
                int read;
                while ((read = in.read(buffer)) > 0) {
                    out.write(buffer, 0, read);
                }
            }
            return;
        }
        if (!to.isDirectory() && !to.mkdirs()) {
            throw new IOException("cannot make " + to);
        }
        for (String name : names) {
            copy(assets, from + "/" + name, new File(to, name));
        }
    }

    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        // Back, while Rust has nothing to close, is the system's own: home, with its predictive preview.
        if (event.getKeyCode() == KeyEvent.KEYCODE_BACK && !wantsBack()) {
            if (event.getAction() == KeyEvent.ACTION_UP && !event.isCanceled()) {
                getOnBackPressedDispatcher().onBackPressed();
            }
            return true;
        }
        return super.dispatchKeyEvent(event);
    }

    @Override
    public WindowInsetsCompat onApplyWindowInsets(View view, WindowInsetsCompat insets) {
        Insets bars = insets.getInsets(WindowInsetsCompat.Type.systemBars() | WindowInsetsCompat.Type.displayCutout());
        Insets ime = insets.getInsets(WindowInsetsCompat.Type.ime());
        insetsChanged(bars.left, bars.top, bars.right, bars.bottom, ime.bottom);
        return super.onApplyWindowInsets(view, insets);
    }

    @Override
    public void onSoftwareKeyboardVisibilityChanged(boolean visible) {
        super.onSoftwareKeyboardVisibilityChanged(visible);
        keyboardShown(visible);
    }
}
