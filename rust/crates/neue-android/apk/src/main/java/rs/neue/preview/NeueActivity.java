package rs.neue.preview;

import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.content.pm.ApplicationInfo;
import android.content.res.AssetManager;
import android.database.Cursor;
import android.net.Uri;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.provider.OpenableColumns;
import android.util.Log;
import android.view.KeyEvent;
import android.view.View;
import androidx.activity.result.ActivityResultLauncher;
import androidx.activity.result.contract.ActivityResultContracts;
import androidx.core.content.FileProvider;
import androidx.core.graphics.Insets;
import androidx.core.view.WindowCompat;
import androidx.core.view.WindowInsetsCompat;
import com.google.androidgamesdk.GameActivity;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.util.List;

/**
 * The preview's builder: GameActivity, which runs the Rust library's {@code android_main} on a thread of its own, with
 * the little Rust cannot reach alone (docs/rust/R5.md):
 *
 * <ul>
 *   <li>The window laid out edge to edge, and the system bars' insets handed to Rust, which keeps the page clear of them.
 *   <li>Back handed to Rust only while it has something to close ({@code BackChain}).
 *   <li>The soft keyboard's coming and going, which GameActivity sees and android-activity does not pass on.
 *   <li>What Rust asks ({@link #ask}, R5.2): the system's document picker for a deck file or a picture of a code, the
 *       camera's scanner ({@link ScanActivity}), a document made to export into, and the share sheet; each answered
 *       through {@link Rust#answered} or {@link Rust#codesRead}, the files read off this thread.
 *   <li>Android's certificate verifier made ready for the network before Rust asks it anything.
 *   <li>A crash still to show is {@link StartActivity}'s: this activity then hands over and starts nothing of Rust's.
 *   <li>The walk's extras, in a debug build alone: the made-up scene seeded ({@code neue.seed}), a crash provoked
 *       ({@code neue.crash}), a document or a picture handed in by the path the picker's answer takes ({@code
 *       neue.document}, {@code neue.picture}), an export written to a file of the app's ({@code neue.export}), a share
 *       ({@code neue.share}) and a request to the pool's host ({@code neue.net}).
 * </ul>
 */
public final class NeueActivity extends GameActivity {
    static {
        // Loaded before GameActivity loads it, so the natives below answer from the first key and inset.
        System.loadLibrary("neue_android");
        Rust.loadedNow();
    }

    /** What Rust asks ({@code src/asks.rs}'s {@code what}). */
    static final int OPEN_DOCUMENT = 1;
    static final int SCAN_CAMERA = 2;
    static final int SCAN_PICTURE = 3;
    static final int CREATE_DOCUMENT = 4;
    static final int SHARE_TEXT = 5;
    static final int SHARE_FILE = 6;

    /** How an ask ended ({@code src/asks.rs}'s {@code outcome}). */
    static final int DONE = 0;
    static final int CANCELLED = 1;
    static final int NO_CAMERA = 2;
    static final int NOT_FOUND = 3;
    static final int FAILED = 4;

    /** What a debug build's walk provokes ({@code src/panics.rs}'s {@code Provoked}). */
    private static final int PANIC = 1;
    private static final int ABORT = 2;
    private static final int EXPORT = 3;
    private static final int SHARE_TEXT_NOW = 4;
    private static final int SHARE_FILE_NOW = 5;
    private static final int NET_CHECK = 6;

    static final String ASK = "NeueAsk";

    /** The deck file's type, as the Kotlin APK writes it ({@code MIME_TYPE}). */
    private static final String MIME_TYPE = "text/plain";

    private static native boolean wantsBack();

    private static native void insetsChanged(int left, int top, int right, int bottom, int ime);

    private static native void keyboardShown(boolean shown);

    private ActivityResultLauncher<String[]> openDocument;
    private ActivityResultLauncher<String[]> openPicture;
    private ActivityResultLauncher<Intent> scanCode;
    private ActivityResultLauncher<String> createDocument;
    /** What the export the picker answers is to hold. */
    private String exportContent;
    /** A debug build's export: written to this file of the app's, as the picker's answer would be. */
    private String exportTarget;
    /** A debug build's picture: handed in when Rust asks for one, as the picker's answer would be. */
    private String pictureTarget;

    private boolean debuggable() {
        return (getApplicationInfo().flags & ApplicationInfo.FLAG_DEBUGGABLE) != 0;
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        // A crash kept from last time is shown first: this activity hands over to the front door and Rust starts
        // nothing. Android comes straight here from a recent task, and right after a native crash, when it makes the
        // activity on top again in a new process, so a native end is looked for here too.
        StartActivity.nativeExits(this);
        boolean crashed = StartActivity.pending(this);
        Rust.hold(crashed);
        if (crashed) {
            super.onCreate(savedInstanceState);
            startActivity(new Intent(this, StartActivity.class));
            finish();
            return;
        }
        Rust.started(PreviewApplication.version(getApplication()), PreviewApplication.systemLine());
        boolean ready = Rust.initNet(getApplicationContext());
        Say.line("NeueNet", "the platform verifier " + (ready ? "is ready" : "is not ready: requests will fail"));
        openDocument = registerForActivityResult(new ActivityResultContracts.OpenDocument(),
                uri -> off(() -> document(uri, OPEN_DOCUMENT)));
        openPicture = registerForActivityResult(new ActivityResultContracts.OpenDocument(),
                uri -> off(() -> picture(uri)));
        scanCode = registerForActivityResult(new ActivityResultContracts.StartActivityForResult(), result -> {
            Intent data = result.getData();
            String text = data != null ? data.getStringExtra(ScanActivity.TEXT) : null;
            if (result.getResultCode() == RESULT_OK && text != null) {
                Rust.codesRead(SCAN_CAMERA, new String[] {text});
            } else if (data != null && data.getBooleanExtra(ScanActivity.NO_CAMERA, false)) {
                Rust.answered(SCAN_CAMERA, NO_CAMERA, "", "");
            } else {
                Rust.answered(SCAN_CAMERA, CANCELLED, "", "");
            }
        });
        createDocument = registerForActivityResult(new ActivityResultContracts.CreateDocument(MIME_TYPE),
                uri -> off(() -> export(uri)));
        WindowCompat.setDecorFitsSystemWindows(getWindow(), false);
        if (getIntent() != null && getIntent().getBooleanExtra("neue.seed", false) && debuggable()) {
            seedScene();
        }
        super.onCreate(savedInstanceState);
        // An activity made again was opened by the intent it already answered.
        if (savedInstanceState == null) {
            walk(getIntent());
        }
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        walk(intent);
    }

    /** The walk's extras, in a debug build alone; a release build ignores them. */
    private void walk(Intent intent) {
        if (intent == null || !debuggable()) {
            return;
        }
        String crash = intent.getStringExtra("neue.crash");
        if ("rust".equals(crash)) {
            Rust.provoke(PANIC);
        } else if ("native".equals(crash)) {
            Rust.provoke(ABORT);
        } else if ("java".equals(crash)) {
            Say.line(StartActivity.CRASH, "a Java exception is thrown on the main thread, as the walk asked");
            new Handler(Looper.getMainLooper()).postDelayed(() -> {
                throw new IllegalStateException("A made-up exception the walk asked for (neue.crash=java)");
            }, 1500);
        }
        String document = intent.getStringExtra("neue.document");
        if (document != null) {
            Say.line(ASK, "document: handed in by the walk, as the picker answers: " + document);
            Uri uri = Uri.fromFile(new File(getFilesDir(), document));
            off(() -> document(uri, OPEN_DOCUMENT));
        }
        pictureTarget = intent.getStringExtra("neue.picture");
        if (pictureTarget != null) {
            Say.line(ASK, "picture: handed in by the walk, as the picker answers: " + pictureTarget);
            Uri uri = Uri.fromFile(new File(getFilesDir(), pictureTarget));
            pictureTarget = null;
            off(() -> picture(uri));
        }
        exportTarget = intent.getStringExtra("neue.export");
        if (exportTarget != null) {
            Rust.provoke(EXPORT);
        }
        String share = intent.getStringExtra("neue.share");
        if ("text".equals(share)) {
            Rust.provoke(SHARE_TEXT_NOW);
        } else if ("file".equals(share)) {
            Rust.provoke(SHARE_FILE_NOW);
        }
        if ("check".equals(intent.getStringExtra("neue.net"))) {
            Rust.provoke(NET_CHECK);
        }
    }

    /** Work off the main thread: a provider downloads as it is read (Kotlin's red team, 2026-10). */
    private static void off(Runnable work) {
        new Thread(work, "neue-ask").start();
    }

    /**
     * What Rust asks: {@code what} one of the numbers above, {@code first} and {@code second} its words (an export's
     * name and content, a share's text and title, or a file's name and content). Called on Rust's thread; done on the
     * main thread.
     */
    public void ask(int what, String first, String second) {
        runOnUiThread(() -> {
            try {
                switch (what) {
                    case OPEN_DOCUMENT:
                        // .ydk has no registered type, so the picker allows anything (Kotlin's importDeck).
                        openDocument.launch(new String[] {"*/*"});
                        break;
                    case SCAN_CAMERA:
                        scanCode.launch(new Intent(this, ScanActivity.class));
                        break;
                    case SCAN_PICTURE:
                        openPicture.launch(new String[] {"image/png", "image/jpeg", "image/webp"});
                        break;
                    case CREATE_DOCUMENT:
                        exportContent = second;
                        if (exportTarget != null) {
                            Uri uri = Uri.fromFile(new File(getFilesDir(), exportTarget));
                            exportTarget = null;
                            Say.line(ASK, "export: written where the walk asked, as the picker answers: " + uri.getLastPathSegment());
                            off(() -> export(uri));
                        } else {
                            createDocument.launch(first);
                        }
                        break;
                    case SHARE_TEXT:
                        shareText(first, second);
                        break;
                    case SHARE_FILE:
                        shareFile(first, second);
                        break;
                    default:
                        Log.w(ASK, "no ask " + what);
                }
            } catch (ActivityNotFoundException e) {
                Say.line(ASK, "nothing on this device answers ask " + what + ": " + e);
                Rust.answered(what, what == SCAN_CAMERA ? NO_CAMERA : FAILED, "", e.toString());
            } catch (RuntimeException e) {
                // A launcher of an activity that is going, a provider that refuses: the ask fails, the app stays.
                Say.line(ASK, "ask " + what + " failed: " + e);
                Rust.answered(what, FAILED, "", e.toString());
            }
        });
    }

    /** A deck file the picker answered: its name and its words to Rust ({@code readDeckFile}); none, put away. */
    private void document(Uri uri, int what) {
        if (uri == null) {
            Rust.answered(what, CANCELLED, "", "");
            return;
        }
        byte[] bytes = bytes(uri);
        if (bytes == null) {
            Rust.answered(what, FAILED, "", "the file could not be read");
            return;
        }
        String name = displayName(uri);
        Rust.answered(what, DONE, name != null ? name : "deck.ydk", new String(bytes, StandardCharsets.UTF_8));
    }

    /** A picture the picker answered: the codes in it to Rust ({@code scanQr(PICTURE)}); none found, said so. */
    private void picture(Uri uri) {
        if (uri == null) {
            Rust.answered(SCAN_PICTURE, CANCELLED, "", "");
            return;
        }
        byte[] bytes = bytes(uri);
        List<String> texts = bytes != null ? Codes.inPicture(bytes) : java.util.Collections.emptyList();
        Say.line(ASK, "picture: " + (bytes != null ? bytes.length : 0) + " bytes, " + texts.size() + " codes in it");
        if (texts.isEmpty()) {
            Rust.answered(SCAN_PICTURE, NOT_FOUND, "", "");
        } else {
            Rust.codesRead(SCAN_PICTURE, texts.toArray(new String[0]));
        }
    }

    /** The export written where the picker answered; none, put away. */
    private void export(Uri uri) {
        String content = exportContent;
        exportContent = null;
        if (uri == null || content == null) {
            Rust.answered(CREATE_DOCUMENT, CANCELLED, "", "");
            return;
        }
        try (OutputStream out = getContentResolver().openOutputStream(uri)) {
            if (out == null) {
                throw new IOException("no stream");
            }
            out.write(content.getBytes(StandardCharsets.UTF_8));
            Rust.answered(CREATE_DOCUMENT, DONE, uri.getLastPathSegment(), content.length() + " characters");
        } catch (Exception e) {
            Rust.answered(CREATE_DOCUMENT, FAILED, "", e.toString());
        }
    }

    /** Words to the share sheet ({@code Platform.shareText}). */
    private void shareText(String text, String title) {
        Intent send = new Intent(Intent.ACTION_SEND);
        send.setType("text/plain");
        send.putExtra(Intent.EXTRA_TEXT, text);
        send.putExtra(Intent.EXTRA_TITLE, title);
        startActivity(Intent.createChooser(send, title));
        Rust.answered(SHARE_TEXT, DONE, title, text.length() + " characters to the share sheet");
    }

    /** A file to the share sheet through the app's own provider ({@code MainActivity.shareDeck}). */
    private void shareFile(String name, String content) {
        try {
            File shared = new File(getCacheDir(), "shared");
            if (!shared.isDirectory() && !shared.mkdirs()) {
                throw new IOException("cannot make " + shared);
            }
            File file = new File(shared, name);
            PreviewApplication.write(file, content);
            Uri uri = FileProvider.getUriForFile(this, getPackageName() + ".fileprovider", file);
            Intent send = new Intent(Intent.ACTION_SEND);
            send.setType(MIME_TYPE);
            send.putExtra(Intent.EXTRA_STREAM, uri);
            send.putExtra(Intent.EXTRA_TITLE, name);
            send.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            startActivity(Intent.createChooser(send, "Share deck"));
            Rust.answered(SHARE_FILE, DONE, name, uri.toString());
        } catch (Exception e) {
            Rust.answered(SHARE_FILE, FAILED, name, e.toString());
        }
    }

    private byte[] bytes(Uri uri) {
        try (InputStream in = getContentResolver().openInputStream(uri)) {
            if (in == null) {
                return null;
            }
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buffer = new byte[8192];
            int n;
            while ((n = in.read(buffer)) > 0) {
                out.write(buffer, 0, n);
            }
            return out.toByteArray();
        } catch (Exception e) {
            return null;
        }
    }

    /** The name the provider gives the document ({@code displayName}); none from a plain file. */
    private String displayName(Uri uri) {
        try (Cursor cursor = getContentResolver().query(uri, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            return cursor != null && cursor.moveToFirst() ? cursor.getString(0) : null;
        } catch (Exception e) {
            return null;
        }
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
