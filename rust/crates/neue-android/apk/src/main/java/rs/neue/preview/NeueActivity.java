package rs.neue.preview;

import android.accessibilityservice.AccessibilityServiceInfo;
import android.annotation.SuppressLint;
import android.Manifest;
import android.app.AlertDialog;
import android.app.DatePickerDialog;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipDescription;
import android.content.ClipboardManager;
import android.content.Intent;
import android.content.pm.ActivityInfo;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.content.pm.ShortcutInfo;
import android.content.pm.ShortcutManager;
import android.content.res.AssetManager;
import android.content.res.Configuration;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.graphics.Point;
import android.graphics.Rect;
import android.graphics.drawable.Icon;
import android.icu.util.ULocale;
import android.net.ConnectivityManager;
import android.net.Network;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.provider.DocumentsContract;
import android.provider.OpenableColumns;
import android.provider.Settings;
import android.util.Log;
import android.text.Editable;
import android.text.Selection;
import android.view.Display;
import android.view.DragAndDropPermissions;
import android.view.DragEvent;
import android.view.HapticFeedbackConstants;
import android.view.InputDevice;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.PointerIcon;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.View;
import android.view.WindowManager;
import android.view.accessibility.AccessibilityEvent;
import android.view.accessibility.AccessibilityManager;
import android.view.inputmethod.InputMethodManager;
import android.view.inputmethod.InputMethodSubtype;
import android.window.OnBackInvokedDispatcher;
import android.window.SystemOnBackInvokedCallbacks;
import androidx.activity.EdgeToEdge;
import androidx.activity.OnBackPressedCallback;
import androidx.activity.SystemBarStyle;
import androidx.activity.result.ActivityResultLauncher;
import androidx.activity.result.contract.ActivityResultContracts;
import androidx.core.content.FileProvider;
import androidx.core.graphics.Insets;
import androidx.core.view.WindowCompat;
import androidx.core.view.WindowInsetsCompat;
import androidx.core.view.WindowInsetsControllerCompat;
import com.google.androidgamesdk.GameActivity;
import com.google.androidgamesdk.gametextinput.InputConnection;
import com.google.androidgamesdk.gametextinput.State;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.time.LocalDate;
import java.time.format.DateTimeParseException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashSet;
import java.util.List;
import java.util.Set;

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
 *   <li>What the front door hands on (R5.3): the companion's shortcut and a deck file another app opened, each acted on
 *       once, never again by an activity Android makes anew.
 *   <li>The screen as Rust asks for it: which way it may turn, its bars' ink and whether it sleeps; the phone's sensors,
 *       listened to only while a card that leans is on show ({@link Tilt}); and the companion's shortcut pinned.
 *   <li>Whether anything that reads the screen is on, told as it changes: Rust puts the page's own words on the view the page
 *       is drawn in ({@link #page}) only while it is.
 *   <li>Android's certificate verifier made ready for the network before Rust asks it anything.
 *   <li>A crash still to show is {@link StartActivity}'s: this activity then hands over and starts nothing of Rust's.
 *   <li>The walk's extras, in a debug build alone: the made-up scene seeded ({@code neue.seed}), with Ai on a made-up
 *       model where one is named ({@code neue.ai}), a crash provoked
 *       ({@code neue.crash}), a document or a picture handed in by the path the picker's answer takes ({@code
 *       neue.document}, {@code neue.picture}), an export written to a file of the app's ({@code neue.export}), a share
 *       ({@code neue.share}), a request to the pool's host ({@code neue.net}), and a take's camera and microphone made up, a
 *       flash and a click together every two seconds ({@code neue.beats}).
 * </ul>
 */
public final class NeueActivity extends GameActivity {
    static {
        // Loaded before GameActivity loads it, so the natives below answer from the first key and inset.
        System.loadLibrary("neue_android");
        Rust.loadedNow();
        Rust.keys(Keys.class);
        Rust.pictures(PictureRead.class);
    }

    /** What Rust asks ({@code src/asks.rs}'s {@code what}). */
    static final int OPEN_DOCUMENT = 1;
    static final int SCAN_CAMERA = 2;
    static final int SCAN_PICTURE = 3;
    static final int CREATE_DOCUMENT = 4;
    static final int SHARE_TEXT = 5;
    static final int SHARE_FILE = 6;
    /** Not asked: a deck file another app opened with this one, answered as the picker's is. */
    static final int HANDED = 7;
    static final int PIN = 8;
    static final int TILT = 9;
    static final int SCREEN = 10;
    static final int BROWSE = 11;
    static final int PICTURE = 12;
    static final int PASTE = 13;
    static final int COPY = 14;
    static final int BACKUP = 15;
    static final int GIVE = 16;
    static final int WORDS = 17;
    static final int CHOOSE_FOLDER = 18;
    static final int PHOTO = 19;
    /** The phone's recogniser and voice ({@code src/voice.rs}'s {@code what}). */
    static final int LISTEN = 20;
    static final int STOP_LISTENING = 21;
    static final int LET_GO = 22;
    static final int READ = 23;
    static final int HUSH = 24;
    /** A take's camera, microphone and encoder ({@link Takes}). */
    static final int TAKES = 25;
    /** A video to the share sheet: its name, and where it is. */
    static final int SHARE_VIDEO = 26;
    /** A newer version's APK to the system's installer. */
    static final int INSTALL = 27;
    /** A presentation's file, artwork for a guide's home and what a review of a guide found, each chosen as a backup is. */
    static final int TALK = 28;
    static final int ART = 29;
    static final int FINDINGS = 30;
    /** A guide's page, in a window of the app's own ({@link GuideActivity}): where it is. */
    static final int GUIDE = 31;
    /** A day, from the system's calendar: the one it opens on, and {@code ink} or {@code paper}. */
    static final int DAY = 32;
    /** The data folder in the Files app ({@link DataFolderProvider}). */
    static final int DATA_FOLDER = 33;
    /** A small tap under the finger, by its name ({@link #feel}). */
    static final int FEEL = 34;
    /** Why the app does not open. */
    static final int STOPPED = 35;
    /** Whether Back has something of the app's to close, {@code on} or {@code off}. */
    static final int BACK = 36;
    /** The page is drawn where Android asked for it ({@link #surfaceRedrawNeededAsync}). */
    static final int DRAWN = 37;
    /** Words for whatever reads the screen, over a page it is told nothing of: the one over the first copy. */
    static final int ANNOUNCE = 38;
    /** What the field that has the keys holds, for the text input beside the page ({@link #tells}). */
    static final int TELLS = 39;
    /** The soft keyboard put away. */
    static final int HUSHED = 40;
    /** A video in the player the person chooses: where it is. */
    static final int PLAY = 41;
    /** Not asked: a picture another app beside this one let go of over the page ({@link #dragged}). */
    static final int DROPPED = 42;
    /** A mouse's pointer over the page: the system's arrow, none, or the app's own picture by {@code give}. */
    static final int POINTER = 43;
    /** Not asked: a picture that a browser let go of over the page by its address alone ({@link #linked}). Done: it is being fetched. */
    static final int LINKED = 44;
    /** What Android lets this app tell of, in Android's own page for it. */
    static final int NOTICES = 45;

    /** How an ask ended ({@code src/asks.rs}'s {@code outcome}). */
    static final int DONE = 0;
    static final int CANCELLED = 1;
    static final int NO_CAMERA = 2;
    static final int NOT_FOUND = 3;
    static final int FAILED = 4;
    /** A file larger than its kind may be ({@link Rust#most}), or than this device can hold. */
    static final int TOO_LARGE = 5;
    /** Its words where the file is under its limit and there is no memory for it ({@code src/limits.rs}). */
    static final String NO_MEMORY = "no memory";

    /** What a debug build's walk provokes ({@code src/panics.rs}'s {@code Provoked}). */
    private static final int PANIC = 1;
    private static final int ABORT = 2;
    private static final int EXPORT = 3;
    private static final int SHARE_TEXT_NOW = 4;
    private static final int SHARE_FILE_NOW = 5;
    private static final int NET_CHECK = 6;
    private static final int PANIC_UNSAVED = 7;

    static final String ASK = "NeueAsk";

    /**
     * What the companion's shortcut asks: the Kotlin APK's own word ({@code OPEN_COMPANION}), since the one it put on somebody's home
     * screen stays there when this app goes over it, and one put there now is read by the Kotlin APK should that ever go over this.
     */
    private static final String COMPANION = "com.kaiharimoto.mastertool.action.DUEL_COMPANION";
    /** What the preview's shortcut asked, on the home screens that have one. */
    private static final String PREVIEWS_COMPANION = "rs.neue.preview.OPEN_COMPANION";

    /** Whether the companion's shortcut opened this. */
    static boolean companion(Intent intent) {
        return COMPANION.equals(intent.getAction()) || PREVIEWS_COMPANION.equals(intent.getAction());
    }

    /** The deck file's type, as the Kotlin APK writes it ({@code MIME_TYPE}). */
    private static final String MIME_TYPE = "text/plain";

    private static native boolean wantsBack();

    /** Back was pressed, and is the app's ({@link #takesBack}). */
    private static native void backPressed();

    private static native void insetsChanged(int left, int top, int right, int bottom, int ime);

    private static native void keyboardShown(boolean shown);

    private ActivityResultLauncher<String[]> openDocument;
    private ActivityResultLauncher<String[]> openPicture;
    private ActivityResultLauncher<String[]> chooseFile;
    /** What the file being chosen is for: {@link #PICTURE}, {@link #BACKUP}, {@link #TALK}, {@link #ART} or {@link #FINDINGS}. */
    private int choosing;
    /** Where {@link #choosing} is kept while the picker stands over the app: Android may make the app again under it. */
    private static final String CHOOSING = "choosing";
    private ActivityResultLauncher<Intent> scanCode;
    private ActivityResultLauncher<String> createDocument;
    private ActivityResultLauncher<String> microphone;
    private ActivityResultLauncher<Uri> openTree;
    private ActivityResultLauncher<String> askCamera;
    private ActivityResultLauncher<Uri> takePicture;
    /** What the export the picker answers is to hold. */
    private String exportContent;
    /** A debug build's export: written to this file of the app's, as the picker's answer would be. */
    private String exportTarget;
    /** A debug build's picture: handed in when Rust asks for one, as the picker's answer would be. */
    private String pictureTarget;
    /** A debug build's picture for the next time the picker is asked for one: what a person would have chosen there. */
    private String pickedTarget;
    /** The phone's sensors, for the card shown alone. */
    private Tilt tilt;
    /** The phone's recogniser and its voice. */
    private Hearing hearing;
    /** What a take is recorded with. */
    private Takes takes;
    /** Whether anything reads the screen, and what is told when that changes. */
    private AccessibilityManager readers;
    private final AccessibilityManager.AccessibilityStateChangeListener reading = on -> reads(on);
    private final AccessibilityManager.TouchExplorationStateChangeListener exploring = on -> reads(readers.isEnabled());
    /** What hears that the device is on a network, while the app is in sight. */
    private ConnectivityManager.NetworkCallback online;
    /** Whether the screen stays on past the system's timeout, as Rust last said. */
    private boolean staysOn;

    /** The text input beside the page, the number of what it was last told, 0 before it, and when the last finger came. */
    private InputConnection input;
    private long telling;
    private long touched;

    /** The keys that went past the input method as they were pressed, and are held; and what of a language says whether they may. */
    private final Set<Integer> straight = new HashSet<>();
    private static final List<String> LETTERS = Arrays.asList("Latn", "Grek", "Cyrl");
    private static final List<String> MADE = Arrays.asList("ja", "ko", "vi", "yue", "zh");
    /** Never past it: Back, and the keys a keyboard has to change what the input method writes. */
    private static final List<Integer> ITS_OWN = Arrays.asList(KeyEvent.KEYCODE_BACK, KeyEvent.KEYCODE_LANGUAGE_SWITCH,
            KeyEvent.KEYCODE_ZENKAKU_HANKAKU, KeyEvent.KEYCODE_EISU, KeyEvent.KEYCODE_MUHENKAN, KeyEvent.KEYCODE_HENKAN,
            KeyEvent.KEYCODE_KATAKANA_HIRAGANA, KeyEvent.KEYCODE_KANA);

    /** Whether the app can be seen, and what waits until it can: Android lets nobody open a page over another app, and says nothing. */
    private boolean inSight;
    private Runnable onceSeen;

    /** Whether a press of Back began here ({@link #dispatchKeyEvent}). */
    private boolean backDown;

    /**
     * Back while the app has something to close, and no longer, as {@code MainActivity}'s own. Android 16 sends an app no key for Back
     * and asks this alone; before it the key comes ({@link #dispatchKeyEvent}), and never this for the same press.
     */
    private final OnBackPressedCallback takesBack = new OnBackPressedCallback(false) {
        @Override
        public void handleOnBackPressed() {
            backPressed();
        }
    };

    /** What Android is told once the page is drawn ({@link #surfaceRedrawNeededAsync}), on the main thread alone. */
    private final List<Runnable> waiting = new ArrayList<>();
    private final Handler main = new Handler(Looper.getMainLooper());
    private final Runnable late = this::drawn;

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
        Rust.watched(debuggable());
        // Upright on a phone, lying down on a tablet, before the first frame: the stored choice replaces it once the
        // settings are read (MainActivity).
        sized(getResources().getConfiguration());
        turn(Rust.firstWay());
        Rust.pinnable(canPin());
        Rust.device(getResources().getConfiguration().fontScale, name());
        Rust.recognises(Hearing.there(this));
        tilt = new Tilt(this);
        microphone = registerForActivityResult(new ActivityResultContracts.RequestPermission(),
                allowed -> hearing.allowed(allowed));
        hearing = new Hearing(this, () -> microphone.launch(Manifest.permission.RECORD_AUDIO));
        takes = new Takes(this, registerForActivityResult(new ActivityResultContracts.RequestPermission(),
                allowed -> takes.allowed(allowed)));
        readers = getSystemService(AccessibilityManager.class);
        if (readers != null) {
            readers.addAccessibilityStateChangeListener(reading);
            readers.addTouchExplorationStateChangeListener(exploring);
            reads(readers.isEnabled());
        }
        Rust.places(new Places(this));
        boolean ready = Rust.initNet(getApplicationContext());
        Say.line("NeueNet", "the platform verifier " + (ready ? "is ready" : "is not ready: requests will fail"));
        Rust.phoneKeys(PhoneKeys.class, getApplicationContext());
        PhoneKeys.here(this);
        openDocument = registerForActivityResult(new ActivityResultContracts.OpenDocument(),
                uri -> off(() -> document(uri, OPEN_DOCUMENT)));
        openPicture = registerForActivityResult(new ActivityResultContracts.OpenDocument(),
                uri -> off(() -> picture(uri)));
        choosing = savedInstanceState != null ? savedInstanceState.getInt(CHOOSING) : 0;
        chooseFile = registerForActivityResult(new ActivityResultContracts.OpenDocument(), uri -> {
            int what = choosing;
            off(() -> chosen(uri, what));
        });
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
        openTree = registerForActivityResult(new ActivityResultContracts.OpenDocumentTree(), this::folder);
        askCamera = registerForActivityResult(new ActivityResultContracts.RequestPermission(), granted -> {
            if (granted) {
                photo();
            } else {
                Rust.answered(PHOTO, NO_CAMERA, "", "");
            }
        });
        takePicture = registerForActivityResult(new ActivityResultContracts.TakePicture(), taken -> off(() -> photographed(taken)));
        if (Build.VERSION.SDK_INT >= 36) {
            // With nothing to close the app goes behind, with Android's preview of what comes. Android's own way ends the activity,
            // whose task the launcher's icon did not begin with it, and with it Undo, the place and Ai's answer under way.
            // `takesBack` is asked before this while it is on, being put there after it.
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT,
                    SystemOnBackInvokedCallbacks.moveTaskToBackCallback(this));
        }
        getOnBackPressedDispatcher().addCallback(this, takesBack);
        WindowCompat.setDecorFitsSystemWindows(getWindow(), false);
        // An activity made again has the first one's intent still, and a deck saved since: the scene is put there once.
        if (savedInstanceState == null && getIntent() != null && getIntent().getBooleanExtra("neue.seed", false) && debuggable()) {
            seedScene();
        }
        super.onCreate(savedInstanceState);
        // The page is one view, and shows what has the keys itself. Android would lay its own mark of that over all of it, 7 %
        // darker, wherever the last press was a key's and the page is given the keys anew (B999). Compose turns it off too.
        mSurfaceView.setDefaultFocusHighlightEnabled(false);
        mSurfaceView.setOnDragListener((view, event) -> dragged(event));
        // Edge to edge as MainActivity asks for it, the bars clear over the page: paper by default, so their icons are dark.
        EdgeToEdge.enable(this, SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT),
                SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT));
        // An activity made again was opened by the intent it already answered.
        if (savedInstanceState == null) {
            opened(getIntent());
            walk(getIntent());
        }
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        opened(intent);
        walk(intent);
    }

    /**
     * What the launcher or another app opened the preview with, handed on by the front door: the companion's shortcut, or a
     * deck file ({@code ACTION_VIEW}), read off this thread and answered as the picker's is.
     */
    private void opened(Intent intent) {
        if (intent == null) {
            return;
        }
        if (companion(intent)) {
            Say.line(ASK, "the companion's shortcut opened the preview");
            Rust.companion();
            return;
        }
        Uri uri = intent.getData();
        if (uri != null) {
            Say.line(ASK, "a file handed over by another app (" + intent.getAction() + ")");
            off(() -> document(uri, HANDED));
        }
    }

    /** How large the device's display is, which the window may be much less of: beside another app, or in a small window. */
    @SuppressWarnings("deprecation")
    private void sized(Configuration now) {
        Display display = getWindowManager().getDefaultDisplay();
        Display.Mode panel = display.getMode();
        Point most = new Point();
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            Rect bounds = getWindowManager().getMaximumWindowMetrics().getBounds();
            most.set(bounds.width(), bounds.height());
        } else {
            display.getRealSize(most);
        }
        int turned = display.getRotation();
        boolean across = turned == Surface.ROTATION_90 || turned == Surface.ROTATION_270;
        int wide = across ? panel.getPhysicalHeight() : panel.getPhysicalWidth();
        int tall = across ? panel.getPhysicalWidth() : panel.getPhysicalHeight();
        Rust.size(most.x, most.y, wide, tall, now.densityDpi);
    }

    /** What the device is called ({@code SyncPlatform.deviceName}): its own name, or its maker's for it. */
    private String name() {
        String named = null;
        try {
            named = Settings.Global.getString(getContentResolver(), "device_name");
        } catch (RuntimeException e) {
            Say.line(ASK, "the device's name was not read: " + e);
        }
        if (named != null && !named.trim().isEmpty()) {
            return named;
        }
        String maker = Build.MANUFACTURER;
        return (maker.isEmpty() ? maker : Character.toTitleCase(maker.charAt(0)) + maker.substring(1)) + " " + Build.MODEL;
    }

    @Override
    public void onTrimMemory(int level) {
        Rust.trim(level);
        super.onTrimMemory(level);
    }

    /** The whole phone is short, and nothing is left to end: the worst there is to say. */
    @Override
    public void onLowMemory() {
        Rust.trim(TRIM_MEMORY_COMPLETE);
        super.onLowMemory();
    }

    @Override
    protected void onSaveInstanceState(Bundle out) {
        super.onSaveInstanceState(out);
        out.putInt(CHOOSING, choosing);
    }

    /** The system's own text size may be another: the activity is not made again for it (the manifest's configChanges). */
    @Override
    public void onConfigurationChanged(Configuration now) {
        super.onConfigurationChanged(now);
        if (tilt != null) {
            sized(now);
            Rust.device(now.fontScale, name());
        }
    }

    @Override
    protected void onStart() {
        super.onStart();
        inSight = true;
        if (hearing != null) {
            hearing.sight(true);
        }
        // Heard of only while the app is in sight: a picture that could not be had is asked for again (B792).
        ConnectivityManager networks = getSystemService(ConnectivityManager.class);
        if (networks != null && online == null) {
            online = new ConnectivityManager.NetworkCallback() {
                @Override
                public void onAvailable(Network network) {
                    Rust.network();
                }
            };
            networks.registerDefaultNetworkCallback(online);
        }
        // onStop let the screen sleep; whatever kept it on keeps it on again (MainActivity.onStart).
        if (staysOn) {
            getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        }
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (readers != null) {
            // One changed for another in the system's settings, over the app, is told to nobody.
            reads(readers.isEnabled());
        }
        if (tilt != null) {
            tilt.front(true);
            // Read again each time the app is looked at: it is changed in the system's settings, over the app.
            Rust.still(Settings.Global.getFloat(getContentResolver(), Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f);
        }
        Runnable waited = onceSeen;
        onceSeen = null;
        if (waited != null) {
            waited.run();
        }
    }

    @Override
    protected void onPause() {
        if (tilt != null) {
            tilt.front(false);
        }
        super.onPause();
    }

    @Override
    protected void onStop() {
        long before = Rust.stops();
        super.onStop();
        inSight = false;
        ConnectivityManager networks = getSystemService(ConnectivityManager.class);
        if (networks != null && online != null) {
            networks.unregisterNetworkCallback(online);
            online = null;
        }
        getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        if (hearing != null) {
            hearing.sight(false);
        }
        // Once this returns Android may end the app, as it does one swiped away from the recent apps at once; and GameActivity's own
        // onStop only waits until Rust's thread has heard of it. What is kept then is waited for: Kotlin's keeps it all in here.
        Rust.kept(before);
    }

    @Override
    protected void onDestroy() {
        PhoneKeys.gone(this);
        if (readers != null) {
            readers.removeAccessibilityStateChangeListener(reading);
            readers.removeTouchExplorationStateChangeListener(exploring);
        }
        if (hearing != null) {
            hearing.close();
        }
        if (takes != null) {
            takes.close();
        }
        super.onDestroy();
    }

    private void reads(boolean on) {
        int spoken = AccessibilityServiceInfo.FEEDBACK_SPOKEN | AccessibilityServiceInfo.FEEDBACK_BRAILLE;
        Rust.reading(on, on && (readers.isTouchExplorationEnabled() || !readers.getEnabledAccessibilityServiceList(spoken).isEmpty()));
    }

    /** The page's words for a screen reader put on the view it is drawn in. Called on Rust's thread, which is called back on it. */
    public void reads() {
        Rust.reads(mSurfaceView);
        // Rust's are put on it in a turn of this thread, and this is the turn after: whoever looked before that saw a view with nothing
        // in it, keeps what it saw, and looks again only where it is told that something changed.
        View page = mSurfaceView;
        page.post(() -> {
            if (page.getParent() != null) {
                page.getParent().notifySubtreeAccessibilityStateChanged(page, page, AccessibilityEvent.CONTENT_CHANGE_TYPE_SUBTREE);
            }
        });
    }

    /**
     * A mouse's pointer over the page is Rust's, as it is with nothing reading the screen: the view would hear it as a finger
     * that explores by touch, which it only is while that is on.
     */
    @Override
    public boolean dispatchGenericMotionEvent(MotionEvent event) {
        boolean explored = readers != null && readers.isTouchExplorationEnabled();
        if (!explored && event.isFromSource(InputDevice.SOURCE_MOUSE)) {
            return onGenericMotionEvent(event);
        }
        return super.dispatchGenericMotionEvent(event);
    }

    /** Which way the screen may turn ({@code MainActivity.applyOrientation}), each respecting the rotation lock. */
    private void turn(String way) {
        int asked = ActivityInfo.SCREEN_ORIENTATION_FULL_USER;
        if ("portrait".equals(way)) {
            asked = ActivityInfo.SCREEN_ORIENTATION_USER_PORTRAIT;
        } else if ("landscape".equals(way)) {
            asked = ActivityInfo.SCREEN_ORIENTATION_USER_LANDSCAPE;
        }
        if (getRequestedOrientation() != asked) {
            setRequestedOrientation(asked);
            Say.line("NeueScreen", "the screen may turn: " + way);
        }
    }

    /** The screen as Rust asks for it ({@code Screen::words}): which way it may turn, its bars' ink, its pace, and whether it sleeps. */
    private void screen(String asked) {
        String[] words = asked.split(" ", 4);
        turn(words[0]);
        boolean paper = "paper".equals(words[1]);
        WindowInsetsControllerCompat bars = WindowCompat.getInsetsController(getWindow(), getWindow().getDecorView());
        bars.setAppearanceLightStatusBars(paper);
        bars.setAppearanceLightNavigationBars(paper);
        // Deep zen asks a screen of 90 or 120 frames for 60; 0 is the screen's own pace again.
        WindowManager.LayoutParams window = getWindow().getAttributes();
        window.preferredRefreshRate = "calm".equals(words[2]) ? 60f : 0f;
        getWindow().setAttributes(window);
        staysOn = "stays on".equals(words[3]);
        if (staysOn) {
            getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        } else {
            getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        }
        boolean on = (getWindow().getAttributes().flags & WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON) != 0;
        Say.line("NeueScreen", "the screen " + (on ? "stays on" : "sleeps by itself") + "; the bars' ink is " + (paper ? "dark" : "light"));
    }

    /** The pointer a mouse has over the page: the page's one view has none of its own, so Android asks the window's. */
    private void points(PointerIcon icon) {
        getWindow().getDecorView().setPointerIcon(icon);
    }

    /** The app's own pointer: straight colour, four bytes a point, of a square whose side and whose tip's place {@code said} says. */
    private void points(String said, byte[] rgba) {
        try {
            String[] words = said.split(" ");
            int side = Integer.parseInt(words[0]);
            int tip = Integer.parseInt(words[1]);
            int[] argb = new int[side * side];
            for (int i = 0; i < argb.length; i++) {
                argb[i] = (rgba[4 * i + 3] & 0xff) << 24 | (rgba[4 * i] & 0xff) << 16 | (rgba[4 * i + 1] & 0xff) << 8 | (rgba[4 * i + 2] & 0xff);
            }
            points(PointerIcon.create(Bitmap.createBitmap(argb, side, side, Bitmap.Config.ARGB_8888), tip, tip));
        } catch (RuntimeException e) {
            // The system's arrow stays.
            Say.line("NeueScreen", "the pointer: " + e);
        }
    }

    /** Whether the launcher can pin a shortcut ({@code canPinCompanion}). */
    private boolean canPin() {
        try {
            ShortcutManager manager = getSystemService(ShortcutManager.class);
            return manager != null && manager.isRequestPinShortcutSupported();
        } catch (RuntimeException e) {
            return false;
        }
    }

    /** The companion's shortcut asked of the launcher ({@code pinCompanion}); its own dialog asks the person. */
    private void pin() {
        Intent door = getPackageManager().getLaunchIntentForPackage(getPackageName());
        if (door == null || !canPin()) {
            Rust.answered(PIN, FAILED, "", "this launcher pins no shortcut");
            return;
        }
        // The front door, by the name the launcher has it under, as Kotlin's: a crash still to show comes first there.
        Intent open = new Intent(COMPANION).setComponent(door.getComponent())
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        ShortcutInfo shortcut = new ShortcutInfo.Builder(this, "duel-companion").setShortLabel("Companion")
                .setLongLabel("Duel Companion").setIcon(Icon.createWithResource(this, R.drawable.ic_duel_companion))
                .setIntent(open).build();
        boolean asked = getSystemService(ShortcutManager.class).requestPinShortcut(shortcut, null);
        Rust.answered(PIN, asked ? DONE : FAILED, "", "");
    }

    /** The walk's extras, in a debug build alone; a release build ignores them. */
    private void walk(Intent intent) {
        if (intent == null || !debuggable()) {
            return;
        }
        Takes.beats |= intent.getBooleanExtra("neue.beats", false);
        String crash = intent.getStringExtra("neue.crash");
        if ("rust".equals(crash)) {
            Rust.provoke(PANIC);
        } else if ("unsaved".equals(crash)) {
            Rust.provoke(PANIC_UNSAVED);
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
        String dropped = intent.getStringExtra("neue.dropped");
        if (dropped != null) {
            Say.line(ASK, "a picture: let go of by the walk, as another app's: " + dropped);
            off(() -> {
                try {
                    // The name alone: the provider lends what lies in its one folder, and nothing beside it.
                    File file = new File(shared(), new File(dropped).getName());
                    Uri uri = FileProvider.getUriForFile(this, getPackageName() + ".fileprovider", file);
                    if (!brought(ClipData.newRawUri("", uri), DROPPED)) {
                        Rust.answered(DROPPED, NOT_FOUND, "", "");
                    }
                } catch (IOException | RuntimeException e) {
                    Say.line(ASK, "the walk's picture was not let go of: " + e.getClass().getSimpleName());
                }
            });
        }
        if (intent.hasExtra("neue.picked")) {
            pickedTarget = intent.getStringExtra("neue.picked");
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
                        if (pickedTarget != null) {
                            Uri uri = Uri.fromFile(new File(getFilesDir(), pickedTarget));
                            pickedTarget = null;
                            Say.line(ASK, "picture: the walk's, as the picker answers: " + uri.getLastPathSegment());
                            off(() -> picture(uri));
                        } else {
                            openPicture.launch(new String[] {"image/png", "image/jpeg", "image/webp"});
                        }
                        break;
                    case CREATE_DOCUMENT:
                        exportContent = second;
                        keepExport(second);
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
                    case PIN:
                        pin();
                        break;
                    case TILT:
                        tilt.want(!"off".equals(first), "light".equals(first));
                        break;
                    case SCREEN:
                        screen(first);
                        break;
                    case POINTER:
                        points(PointerIcon.getSystemIcon(this, "none".equals(first) ? PointerIcon.TYPE_NULL : PointerIcon.TYPE_DEFAULT));
                        break;
                    case BROWSE:
                        startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(first)));
                        break;
                    case LISTEN:
                        hearing.listen(first, second);
                        break;
                    case STOP_LISTENING:
                        hearing.stop(first);
                        break;
                    case LET_GO:
                        hearing.letGo(first);
                        break;
                    case READ:
                        hearing.read(first, second);
                        break;
                    case HUSH:
                        hearing.hush();
                        break;
                    case TAKES:
                        takes.ask(first, second);
                        break;
                    case SHARE_VIDEO:
                        off(() -> shareVideo(first, new File(second)));
                        break;
                    case PLAY:
                        play(new File(first));
                        break;
                    case INSTALL:
                        off(() -> install(first, new File(second)));
                        break;
                    case GUIDE:
                        startActivity(new Intent(this, GuideActivity.class).putExtra(GuideActivity.PAGE, first));
                        Rust.answered(GUIDE, DONE, "", "");
                        break;
                    case FEEL:
                        getWindow().getDecorView().performHapticFeedback(feel(first));
                        break;
                    case TELLS:
                        tells(first, second.split(" "));
                        break;
                    case HUSHED:
                        input.setSoftKeyboardActive(false, 0);
                        break;
                    case ANNOUNCE:
                        mSurfaceView.announceForAccessibility(first);
                        break;
                    case DRAWN:
                        drawn();
                        break;
                    case BACK:
                        takesBack.setEnabled("on".equals(first));
                        break;
                    case STOPPED:
                        new AlertDialog.Builder(this)
                                .setTitle(PreviewApplication.called + " could not open your data")
                                .setMessage(first)
                                .setPositiveButton("Close", (dialog, which) -> finishAndRemoveTask())
                                .setCancelable(false)
                                .show();
                        break;
                    case DAY:
                        day(first, "ink".equals(second));
                        break;
                    case DATA_FOLDER:
                        dataFolder(first);
                        break;
                    case PICTURE:
                    case BACKUP:
                    case TALK:
                    case ART:
                    case FINDINGS:
                        choosing = what;
                        chooseFile.launch(what == PICTURE ? new String[] {"image/jpeg", "image/png", "image/webp"} : new String[] {"*/*"});
                        break;
                    case PASTE:
                        // Read while the window has the keys, which is when Android lets it be.
                        ClipData clip = clipboard().getPrimaryClip();
                        off(() -> brought(clip, PASTE));
                        break;
                    case PHOTO:
                        // Held by the manifest for the scanner, so it is asked for first: the camera's own app refuses without it.
                        if (checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) {
                            photo();
                        } else {
                            askCamera.launch(Manifest.permission.CAMERA);
                        }
                        break;
                    case CHOOSE_FOLDER:
                        openTree.launch(null);
                        break;
                    case NOTICES:
                        startActivity(new Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                                .putExtra(Settings.EXTRA_APP_PACKAGE, getPackageName()));
                        break;
                    case COPY:
                        clipboard().setPrimaryClip(ClipData.newPlainText("Neue Master Tool", first));
                        Rust.answered(COPY, DONE, second, "");
                        break;
                    case WORDS:
                        ClipData kept = clipboard().getPrimaryClip();
                        CharSequence words = kept == null || kept.getItemCount() == 0 ? null : kept.getItemAt(0).getText();
                        Rust.answered(WORDS, words == null ? CANCELLED : DONE, "", words == null ? "" : words.toString());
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

    /** The data folder's document {@code id} in the Files app, else its root there ({@code Platform.openFolder}). */
    private void dataFolder(String id) {
        String lent = getPackageName() + ".data";
        Intent document = new Intent(Intent.ACTION_VIEW)
                .setDataAndType(DocumentsContract.buildDocumentUri(lent, id), DocumentsContract.Document.MIME_TYPE_DIR);
        Intent root = new Intent(Intent.ACTION_VIEW)
                .setDataAndType(DocumentsContract.buildRootUri(lent, id), DocumentsContract.Root.MIME_TYPE_ITEM);
        try {
            startActivity(document.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION));
        } catch (ActivityNotFoundException | SecurityException e) {
            startActivity(root.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION));
        }
    }

    /**
     * A tap in Android's own words ({@code Feel.android.kt}): the newer ones are what the system tunes to each device, and an
     * older one has the nearest it knows. The system gives none where the person turned touch feedback off, and it needs no
     * permission.
     */
    private static int feel(String tap) {
        int api = Build.VERSION.SDK_INT;
        switch (tap) {
            case "PEEK":
                return HapticFeedbackConstants.LONG_PRESS;
            case "LIFT":
                return api >= 34 ? HapticFeedbackConstants.DRAG_START
                        : api >= 30 ? HapticFeedbackConstants.GESTURE_START : HapticFeedbackConstants.VIRTUAL_KEY;
            case "DETENT":
            case "FLIP":
                return api >= 34 ? HapticFeedbackConstants.SEGMENT_FREQUENT_TICK : HapticFeedbackConstants.CLOCK_TICK;
            case "LAND":
                return api >= 30 ? HapticFeedbackConstants.GESTURE_END : HapticFeedbackConstants.KEYBOARD_TAP;
            case "STACK":
            case "DEAL":
                return api >= 30 ? HapticFeedbackConstants.CONFIRM : HapticFeedbackConstants.VIRTUAL_KEY;
            case "SLIDE":
                return api >= 34 ? HapticFeedbackConstants.SEGMENT_TICK : HapticFeedbackConstants.KEYBOARD_TAP;
            default:
                return HapticFeedbackConstants.CLOCK_TICK;
        }
    }

    /**
     * Android's own calendar, in paper or ink as the app is ({@code MainActivity.pickDay}), opened on {@code opensOn} or
     * today. The day chosen is told before the calendar goes, so what is told as it goes is that none was.
     */
    private void day(String opensOn, boolean ink) {
        LocalDate start;
        try {
            start = LocalDate.parse(opensOn);
        } catch (DateTimeParseException e) {
            start = LocalDate.now();
        }
        boolean[] chosen = {false};
        DatePickerDialog dialog = new DatePickerDialog(this, ink ? R.style.NeueDayInk : R.style.NeueDayPaper, (view, year, month, day) -> {
            chosen[0] = true;
            Rust.answered(DAY, DONE, LocalDate.of(year, month + 1, day).toString(), "");
        }, start.getYear(), start.getMonthValue() - 1, start.getDayOfMonth());
        dialog.setOnDismissListener(gone -> {
            if (!chosen[0]) {
                Rust.answered(DAY, CANCELLED, "", "");
            }
        });
        dialog.show();
    }

    /** A picture for a card or another file the picker answered, whole ({@code Platform.pick}). */
    private void chosen(Uri uri, int what) {
        if (uri == null) {
            Rust.answered(what, CANCELLED, "", "");
            return;
        }
        String name = displayName(uri);
        name = name != null ? name : "file";
        byte[] bytes;
        try {
            // A backup is as large as what it holds: it has no limit but the device's.
            bytes = bytes(uri, what == BACKUP ? Integer.MAX_VALUE : Rust.most(what));
            if (what == PICTURE && bytes != null) {
                PictureRead read = readable(name, bytes);
                name = read.name;
                bytes = read.bytes;
            }
        } catch (IOException e) {
            Rust.answered(what, FAILED, name, "the file could not be read");
            return;
        } catch (OutOfMemoryError e) {
            Rust.answered(what, TOO_LARGE, "", NO_MEMORY);
            return;
        }
        if (bytes != null) {
            Rust.picked(what, name, bytes);
        } else {
            Rust.answered(what, TOO_LARGE, "", what == BACKUP ? NO_MEMORY : "");
        }
    }

    /** Where a photo is written: one place, so an activity made again under the camera still finds it. */
    private File photoFile() throws IOException {
        return new File(shared(), "photo.jpg");
    }

    /** The device's own camera opened, its photo for Ai to see ({@code MainActivity.photo}). */
    private void photo() {
        try {
            File file = photoFile();
            if (file.exists() && !file.delete()) {
                throw new IOException("the last photo stands there");
            }
            takePicture.launch(FileProvider.getUriForFile(this, getPackageName() + ".fileprovider", file));
        } catch (IOException | RuntimeException e) {
            Say.line(ASK, "the camera was not opened: " + e.getClass().getSimpleName());
            Rust.answered(PHOTO, FAILED, "", "");
        }
    }

    /** The photo, turned upright as it is decoded ({@code faces::decode}); none taken, put away. It is kept nowhere here. */
    private void photographed(boolean taken) {
        File file = null;
        try {
            file = photoFile();
            byte[] bytes = null;
            if (taken && file.length() > 0) {
                try (InputStream in = new FileInputStream(file)) {
                    bytes = Whole.read(in, Rust.most(PICTURE));
                }
                if (bytes == null) {
                    Rust.answered(PHOTO, TOO_LARGE, "", "");
                }
            } else {
                Rust.answered(PHOTO, CANCELLED, "", "");
            }
            if (bytes != null) {
                Rust.picked(PHOTO, "photo.jpg", bytes);
            }
        } catch (IOException e) {
            Rust.answered(PHOTO, FAILED, "photo.jpg", "the photo could not be read");
        } catch (OutOfMemoryError e) {
            Rust.answered(PHOTO, TOO_LARGE, "", NO_MEMORY);
        } finally {
            // However it went: none stays here.
            if (file != null && file.exists() && !file.delete()) {
                Say.line(ASK, "the photo was not deleted");
            }
        }
    }

    /**
     * What another app beside this one carries over the page: a picture is taken as it is let go of ({@code droppedPicture}), and
     * nothing else. Android lets it be read by the grant asked for that one drop, which goes back once it is read. A browser may
     * carry no more than the picture's address ({@code droppedLink}), which is fetched once the grant went back.
     */
    private boolean dragged(DragEvent event) {
        if (event.getAction() == DragEvent.ACTION_DRAG_STARTED) {
            ClipDescription carried = event.getClipDescription();
            return carried != null && (carried.hasMimeType("image/*") || carried.hasMimeType("text/html")
                    || carried.hasMimeType("text/uri-list") || carried.hasMimeType("text/plain"));
        }
        if (event.getAction() == DragEvent.ACTION_DROP) {
            ClipData clip = event.getClipData();
            DragAndDropPermissions grant = requestDragAndDropPermissions(event);
            off(() -> {
                boolean linked = false;
                try {
                    if (ours(clip)) {
                        // This app lets go of nothing over itself: another names a file of ours, and gets no further with it.
                        Rust.answered(DROPPED, NOT_FOUND, "", "");
                    } else {
                        linked = !brought(clip, DROPPED);
                    }
                } finally {
                    if (grant != null) {
                        grant.release();
                    }
                }
                if (linked) {
                    linked(clip);
                }
            });
        }
        return true;
    }

    /** Whether {@code clip} names anything that this app itself lends. */
    private boolean ours(ClipData clip) {
        for (int i = 0; clip != null && i < clip.getItemCount(); i++) {
            Uri uri = clip.getItemAt(i).getUri();
            String lender = uri != null ? uri.getAuthority() : null;
            // A user's number may stand before it.
            if (lender != null && lender.substring(lender.lastIndexOf('@') + 1).startsWith(getPackageName() + ".")) {
                return true;
            }
        }
        return false;
    }

    /** The picture at the address a browser let go of ({@code fetchPicture}): what it says it is called is nobody's to go by. */
    private void linked(ClipData clip) {
        String address = null;
        for (int i = 0; clip != null && address == null && i < clip.getItemCount(); i++) {
            ClipData.Item item = clip.getItemAt(i);
            CharSequence words = item.getText() != null ? item.getText() : item.getUri() != null ? item.getUri().toString() : "";
            address = Rust.pictureAt(item.getHtmlText() != null ? item.getHtmlText() : "", words.toString());
        }
        if (address == null) {
            Rust.answered(DROPPED, NOT_FOUND, "", "");
            return;
        }
        try {
            byte[] bytes = Rust.fetched(address);
            if (bytes == null) {
                Rust.answered(LINKED, NOT_FOUND, "", "");
                return;
            }
            PictureRead read = readable("dropped.png", bytes);
            Rust.picked(LINKED, read.name, read.bytes);
        } catch (OutOfMemoryError e) {
            Rust.answered(LINKED, TOO_LARGE, "", NO_MEMORY);
        }
    }

    /**
     * The first picture on the clipboard, or in what was let go of here ({@code pictureIn}); none, said so, but of what was let go of
     * here: whether there was one is given back, since it may name one by its address.
     */
    private boolean brought(ClipData clip, int what) {
        for (int i = 0; clip != null && i < clip.getItemCount(); i++) {
            Uri uri = clip.getItemAt(i).getUri();
            String type = null;
            try {
                type = uri != null ? getContentResolver().getType(uri) : null;
            } catch (RuntimeException e) {
                Say.line(ASK, "a picture's type was not read: " + e.getClass().getSimpleName());
            }
            if (uri == null || type != null && !type.startsWith("image/")) {
                continue;
            }
            // Another app's own words for where it lies are never the way to a file of this one's.
            if (what == DROPPED && !"content".equals(uri.getScheme())) {
                continue;
            }
            try {
                byte[] bytes = bytes(uri, Rust.most(PICTURE));
                if (bytes == null) {
                    Rust.answered(what, TOO_LARGE, "", "");
                    return true;
                }
                String name = displayName(uri);
                PictureRead read = readable(name != null ? name : what == PASTE ? "pasted.png" : "picture.png", bytes);
                Rust.picked(what, read.name, read.bytes);
                return true;
            } catch (IOException e) {
                Say.line(ASK, "a picture was not read: " + e.getClass().getSimpleName());
            } catch (OutOfMemoryError e) {
                Rust.answered(what, TOO_LARGE, "", NO_MEMORY);
                return true;
            }
        }
        if (what != DROPPED) {
            Rust.answered(what, NOT_FOUND, "", "");
        }
        return false;
    }

    /**
     * A file of bytes to the share sheet ({@code deliverFile}), written off this thread into the one folder the provider hands
     * out; why it could not be, in Kotlin's words. The pointer's picture comes this way too, and is no file. Called on Rust's thread.
     */
    public void give(int what, String name, String type, byte[] bytes) {
        if (what == POINTER) {
            runOnUiThread(() -> points(name, bytes));
            return;
        }
        off(() -> {
            Uri uri;
            try {
                File file = new File(shared(), name);
                try (OutputStream out = new FileOutputStream(file)) {
                    out.write(bytes);
                }
                uri = FileProvider.getUriForFile(this, getPackageName() + ".fileprovider", file);
            } catch (Exception e) {
                Say.line(ASK, "give: " + e);
                Rust.answered(what, FAILED, name, name + " could not be written");
                return;
            }
            runOnUiThread(() -> {
                try {
                    Intent send = new Intent(Intent.ACTION_SEND);
                    send.setType(type);
                    send.putExtra(Intent.EXTRA_STREAM, uri);
                    send.putExtra(Intent.EXTRA_TITLE, name);
                    send.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
                    startActivity(Intent.createChooser(send, name));
                    Rust.answered(what, DONE, name, "");
                } catch (RuntimeException e) {
                    Say.line(ASK, "give: " + e);
                    Rust.answered(what, FAILED, name, "Nothing here can take a " + type + " file");
                }
            });
        });
    }

    /** The cache's folder that the provider hands out ({@code file_paths.xml}), made when it is not there. */
    private File shared() throws IOException {
        File shared = new File(getCacheDir(), "shared");
        if (!shared.isDirectory() && !shared.mkdirs()) {
            throw new IOException("cannot make " + shared);
        }
        return shared;
    }

    private ClipboardManager clipboard() {
        return (ClipboardManager) getSystemService(CLIPBOARD_SERVICE);
    }

    /** A deck file the picker answered: its name and its words to Rust ({@code readDeckFile}); none, put away. */
    private void document(Uri uri, int what) {
        if (uri == null) {
            Rust.answered(what, CANCELLED, "", "");
            return;
        }
        try {
            byte[] bytes = bytes(uri, Rust.most(OPEN_DOCUMENT));
            if (bytes == null) {
                Rust.answered(what, TOO_LARGE, "", "");
                return;
            }
            String name = displayName(uri);
            Rust.answered(what, DONE, name != null ? name : "deck.ydk", Rust.words(bytes));
        } catch (IOException e) {
            Rust.answered(what, FAILED, "", "the file could not be read");
        } catch (OutOfMemoryError e) {
            Rust.answered(what, TOO_LARGE, "", NO_MEMORY);
        }
    }

    /** The folder the picker granted, the app's to read and write after a restart ({@code pickTree}); none, put away. */
    private void folder(Uri uri) {
        if (uri == null) {
            Rust.answered(CHOOSE_FOLDER, CANCELLED, "", "");
            return;
        }
        try {
            getContentResolver().takePersistableUriPermission(uri,
                    Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_WRITE_URI_PERMISSION);
        } catch (RuntimeException e) {
            // A provider that keeps no grant: the folder is the app's until it ends, and is then asked for again.
            Say.line(ASK, "the folder's grant was not kept: " + e.getClass().getSimpleName());
        }
        Rust.answered(CHOOSE_FOLDER, DONE, uri.toString(), "");
    }

    /** A picture the picker answered: the codes in it to Rust ({@code scanQr(PICTURE)}); none found, said so. */
    private void picture(Uri uri) {
        if (uri == null) {
            Rust.answered(SCAN_PICTURE, CANCELLED, "", "");
            return;
        }
        byte[] bytes;
        try {
            bytes = bytes(uri, Rust.most(PICTURE));
        } catch (IOException e) {
            Rust.answered(SCAN_PICTURE, FAILED, "", "the picture could not be read");
            return;
        } catch (OutOfMemoryError e) {
            Rust.answered(SCAN_PICTURE, TOO_LARGE, "", NO_MEMORY);
            return;
        }
        if (bytes == null) {
            Rust.answered(SCAN_PICTURE, TOO_LARGE, "", "");
            return;
        }
        List<String> texts = Codes.inPicture(bytes);
        Say.line(ASK, "picture: " + bytes.length + " bytes, " + texts.size() + " codes in it");
        if (texts.isEmpty()) {
            Rust.answered(SCAN_PICTURE, NOT_FOUND, "", "");
        } else {
            Rust.codesRead(SCAN_PICTURE, texts.toArray(new String[0]));
        }
    }

    /** What is being exported, kept while the picker stands over the app: Android may make the app again under it. */
    private File exportFile() {
        return new File(getCacheDir(), "asked-export.txt");
    }

    private void keepExport(String content) {
        off(() -> {
            try {
                PreviewApplication.write(exportFile(), content);
            } catch (IOException e) {
                Say.line(ASK, "export: not kept for an app made again: " + e);
            }
        });
    }

    private String keptExport() {
        if (!exportFile().isFile()) {
            return null;
        }
        try {
            byte[] kept = bytes(Uri.fromFile(exportFile()), Long.MAX_VALUE);
            return kept != null ? new String(kept, StandardCharsets.UTF_8) : null;
        } catch (IOException | OutOfMemoryError e) {
            return null;
        }
    }

    /** The export written where the picker answered; none, put away. */
    private void export(Uri uri) {
        String content = exportContent != null ? exportContent : keptExport();
        exportContent = null;
        exportFile().delete();
        if (uri == null) {
            Rust.answered(CREATE_DOCUMENT, CANCELLED, "", "");
            return;
        }
        if (content == null) {
            // The picker has made the file already, and it is empty: never without a word.
            Rust.answered(CREATE_DOCUMENT, FAILED, "", "the deck was lost while the file was chosen. Export it again");
            return;
        }
        // "wt": some places keep the end of a longer old file unless they are asked to cut it (B509).
        try (OutputStream out = getContentResolver().openOutputStream(uri, "wt")) {
            if (out == null) {
                throw new IOException("no stream");
            }
            out.write(content.getBytes(StandardCharsets.UTF_8));
            Rust.answered(CREATE_DOCUMENT, DONE, uri.getLastPathSegment(), content.length() + " characters");
        } catch (Exception e) {
            String why = e.getMessage();
            Rust.answered(CREATE_DOCUMENT, FAILED, "", why != null ? why : e.getClass().getSimpleName());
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
            // A name a person gives a deck may hold what a file's may not: "Fire/Water" is one file, not one in a folder.
            File file = new File(shared(), name.replaceAll("[\\\\/:*?\"<>|\\p{Cntrl}]", " "));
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

    /**
     * A newer version to the system's installer ({@code handOffInstaller}), from the cache, which is what the app's FileProvider may
     * hand out. Android asks once whether this app may install others; until it may, its page for that is opened instead, and the
     * person comes back and presses Download again. A download takes minutes, and whoever did something else meanwhile finds either
     * page as they come back.
     */
    private void install(String name, File from) {
        try {
            if (!getPackageManager().canRequestPackageInstalls()) {
                whenSeen(() -> {
                    try {
                        startActivity(new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:" + getPackageName())));
                        Rust.answered(INSTALL, CANCELLED, name, "");
                    } catch (RuntimeException e) {
                        Rust.answered(INSTALL, FAILED, name, "Android would not show where updates are allowed");
                    }
                });
                return;
            }
            File updates = new File(getCacheDir(), "updates");
            File[] old = updates.listFiles();
            if (old != null) {
                for (File one : old) {
                    one.delete();
                }
            }
            if (!updates.isDirectory() && !updates.mkdirs()) {
                throw new IOException("cannot make " + updates);
            }
            File file = new File(updates, from.getName());
            try (InputStream in = new FileInputStream(from); OutputStream out = new FileOutputStream(file)) {
                byte[] buffer = new byte[1 << 16];
                int read;
                while ((read = in.read(buffer)) > 0) {
                    out.write(buffer, 0, read);
                }
            }
            Uri uri = FileProvider.getUriForFile(this, getPackageName() + ".fileprovider", file);
            // Asked to install, not to view: only an installer answers this (Kotlin's Download.android.kt says why).
            Intent install = new Intent(Intent.ACTION_INSTALL_PACKAGE);
            install.setDataAndType(uri, "application/vnd.android.package-archive");
            install.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            whenSeen(() -> {
                try {
                    startActivity(install);
                    Rust.answered(INSTALL, DONE, name, "");
                } catch (RuntimeException e) {
                    Rust.answered(INSTALL, FAILED, name, "nothing here installs an app");
                }
            });
        } catch (Exception e) {
            Rust.answered(INSTALL, FAILED, name, e.toString());
        }
    }

    /** {@code opens} once the app can be seen, at once where it can. The last to wait is the one that is opened. */
    private void whenSeen(Runnable opens) {
        runOnUiThread(() -> {
            if (inSight) {
                opens.run();
            } else {
                onceSeen = opens;
            }
        });
    }

    /** A take's video to the share sheet ({@code deliverCopy}): a copy of it, made off the main thread, for it is large. */
    private void shareVideo(String name, File from) {
        try {
            File shared = new File(getCacheDir(), "shared");
            if (!shared.isDirectory() && !shared.mkdirs()) {
                throw new IOException("cannot make " + shared);
            }
            File file = new File(shared, name.replaceAll("[\\\\/:*?\"<>|\\p{Cntrl}]", " "));
            try (InputStream in = new FileInputStream(from); OutputStream out = new FileOutputStream(file)) {
                byte[] buffer = new byte[1 << 16];
                int read;
                while ((read = in.read(buffer)) > 0) {
                    out.write(buffer, 0, read);
                }
            }
            Uri uri = FileProvider.getUriForFile(this, getPackageName() + ".fileprovider", file);
            Intent send = new Intent(Intent.ACTION_SEND);
            send.setType("video/mp4");
            send.putExtra(Intent.EXTRA_STREAM, uri);
            send.putExtra(Intent.EXTRA_TITLE, name);
            send.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            runOnUiThread(() -> {
                try {
                    startActivity(Intent.createChooser(send, name));
                    Rust.answered(SHARE_VIDEO, DONE, name, "");
                } catch (RuntimeException e) {
                    Rust.answered(SHARE_VIDEO, FAILED, name, "nothing here can take a video");
                }
            });
        } catch (Exception e) {
            Rust.answered(SHARE_VIDEO, FAILED, name, e.toString());
        }
    }

    /** A take's video in the player the person chooses ({@code openNow}): lent where it stands, that one file and to that app alone. */
    private void play(File video) {
        try {
            Uri uri = FileProvider.getUriForFile(this, getPackageName() + ".fileprovider", video);
            Intent view = new Intent(Intent.ACTION_VIEW);
            view.setDataAndType(uri, "video/mp4");
            view.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            startActivity(Intent.createChooser(view, null));
            Rust.answered(PLAY, DONE, video.getName(), "");
        } catch (RuntimeException e) {
            // For the log, by its kind alone: its words may hold the video's name.
            Rust.answered(PLAY, FAILED, video.getName(), e.getClass().getSimpleName());
        }
    }

    /** A picture that came in, as the app reads it ({@link PictureRead}); one made another kind, said so in the log. */
    private static PictureRead readable(String name, byte[] bytes) {
        PictureRead read = PictureRead.of(name, bytes);
        if (read.bytes != bytes) {
            Say.line(ASK, "a picture of another kind, " + read.said(bytes.length));
        }
        return read;
    }

    /** What {@code uri} holds; null where that is more than {@code most} bytes. One this device cannot hold is thrown. */
    private byte[] bytes(Uri uri, long most) throws IOException {
        try (InputStream in = getContentResolver().openInputStream(uri)) {
            if (in == null) {
                throw new IOException("no stream");
            }
            return Whole.read(in, most);
        } catch (RuntimeException e) {
            // A provider that refuses, or that failed inside.
            throw new IOException(e);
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
            File seed = new File(getFilesDir(), "seed");
            copy(getAssets(), "scene", seed);
            // Where a made-up model of the walk's answers, for Ai to be on with.
            String model = getIntent().getStringExtra("neue.ai");
            if (model != null) {
                try (OutputStream out = new FileOutputStream(new File(seed, "ai"))) {
                    out.write(model.getBytes(StandardCharsets.UTF_8));
                }
            }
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

    /**
     * A keyboard's own keys go to Rust in one row with the fingers, and never to the text input beside it. That one takes none until
     * it is shown, some time after the tap that chose the field: whoever typed at once lost the first letters (B1431). What the soft
     * keyboard sends as a key says so itself, and is its own.
     */
    @Override
    protected InputEnabledSurfaceView createSurfaceView() {
        return new InputEnabledSurfaceView(this) {
            @Override
            public void setOnKeyListener(View.OnKeyListener beside) {
                input = (InputConnection) beside;
                super.setOnKeyListener((view, code, event) ->
                        (event.getFlags() & KeyEvent.FLAG_SOFT_KEYBOARD) != 0 && input.onKey(view, code, event));
            }

            @Override
            public boolean onKeyPreIme(int code, KeyEvent event) {
                return goesStraight(code, event) || super.onKeyPreIme(code, event);
            }
        };
    }

    /**
     * A key of a keyboard's own, done with before the input method hears of it. Android hands it to that one first, and Android 16's
     * keeps the letters and writes them itself: whatever it writes while the app tells it what a field holds goes to a connection that
     * is no more, and is lost without a word (B1431). Where a letter is a key it is needed for none of them. A key that is let go of
     * goes the way it was pressed.
     */
    private boolean goesStraight(int code, KeyEvent event) {
        if (ITS_OWN.contains(code) || (event.getFlags() & KeyEvent.FLAG_SOFT_KEYBOARD) != 0) {
            return false;
        }
        if (event.getAction() == KeyEvent.ACTION_UP) {
            return straight.remove(code) && onKeyUp(code, event);
        }
        if (event.getAction() != KeyEvent.ACTION_DOWN || !straight.contains(code) && !aLetterIsAKey()) {
            return false;
        }
        boolean taken = onKeyDown(code, event);
        if (taken) {
            straight.add(code);
        }
        return taken;
    }

    /**
     * Whether what is written with the input method now has a key for each letter: a language in Latin, Greek or Cyrillic script. The
     * others are made of several keys by the input method, which has to have them. For one that names no language, or "zz", which is
     * none, all the device's are asked.
     */
    @SuppressWarnings("deprecation")
    private boolean aLetterIsAKey() {
        InputMethodSubtype now = getSystemService(InputMethodManager.class).getCurrentInputMethodSubtype();
        String tag = now == null ? "" : now.getLanguageTag();
        if (now != null && tag.isEmpty()) {
            tag = now.getLocale().replace('_', '-');
        }
        if (tag.isEmpty() || tag.split("-")[0].equals("zz")) {
            tag = getResources().getConfiguration().getLocales().toLanguageTags();
        }
        for (String one : tag.split(",")) {
            ULocale likely = ULocale.addLikelySubtags(ULocale.forLanguageTag(one));
            if (!LETTERS.contains(likely.getScript()) || MADE.contains(likely.getLanguage())) {
                return false;
            }
        }
        return true;
    }

    /**
     * The text input told that the field with the keys holds {@code text}: the telling's number and what is chosen, and for a field that
     * has just taken them what its keyboard is to be, which is shown then. All of it here, one after the other on this thread, and
     * answered with what the input holds now ({@code src/typing.rs} says why).
     */
    private void tells(String text, String[] of) {
        if (of.length > 3) {
            setImeEditorInfoFields(Integer.parseInt(of[3]), Integer.parseInt(of[4]), Integer.parseInt(of[5]));
        }
        telling = 0;
        input.setState(new State(text, Integer.parseInt(of[1]), Integer.parseInt(of[2]), -1, -1));
        telling = Long.parseLong(of[0]);
        if (of.length > 3) {
            input.setSoftKeyboardActive(true, 0);
            Say.line("NeueKeys", aLetterIsAKey() ? "a keyboard's go straight to the page" : "a keyboard's go by the input method");
        }
        Editable holds = input.getEditable();
        Rust.wrote(telling, holds.toString(), Selection.getSelectionStart(holds), Selection.getSelectionEnd(holds), -1, -1, touched);
    }

    /** The text input says what it holds: with the number of the telling that was made from, and never by the way of the library's own. */
    @Override
    public void stateChanged(State now, boolean dismissed) {
        if (telling != 0) {
            Rust.wrote(telling, now.text, now.selectionStart, now.selectionEnd, now.composingRegionStart, now.composingRegionEnd, touched);
        }
    }

    @Override
    public boolean dispatchTouchEvent(MotionEvent event) {
        touched = event.getEventTime();
        return super.dispatchTouchEvent(event);
    }

    // Android's own asking is answered too, where it asks (`takesBack` and the one beside it): lint knows only the other half.
    @SuppressLint("GestureBackNavigation")
    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        // Back is never a key of the game's: while Rust has something to close it is told, once a press, and else the app goes behind
        // what was there before it. Rust's word is newer than the callback's, which may not have come yet.
        if (event.getKeyCode() == KeyEvent.KEYCODE_BACK) {
            if (event.getAction() == KeyEvent.ACTION_DOWN) {
                backDown = true;
                return true;
            }
            // Android 16 asks for Back by `takesBack` and sends no key for it, but for the end of a press that put the keyboard away. An
            // end whose beginning went elsewhere is no press of the app's: it would close the page under the keyboard as well.
            boolean whole = backDown;
            backDown = false;
            if (whole && !event.isCanceled()) {
                if (wantsBack()) {
                    backPressed();
                } else {
                    moveTaskToBack(true);
                }
            }
            return true;
        }
        return super.dispatchKeyEvent(event);
    }

    /**
     * The window is shown once Rust has drawn on its surface, and not before: until then the surface is black, for a moment at every
     * return to the app. Android is kept waiting a second at most from the first asking, whatever becomes of the drawing.
     */
    @Override
    public void surfaceRedrawNeededAsync(SurfaceHolder holder, Runnable finished) {
        waiting.add(finished);
        surfaceRedrawNeeded(holder);
        if (waiting.size() == 1) {
            main.postDelayed(late, 1000);
        }
    }

    private void drawn() {
        main.removeCallbacks(late);
        List<Runnable> all = new ArrayList<>(waiting);
        waiting.clear();
        for (Runnable finished : all) {
            finished.run();
        }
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
