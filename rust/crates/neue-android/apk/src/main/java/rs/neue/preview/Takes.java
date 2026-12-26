package rs.neue.preview;

import android.Manifest;
import android.app.Activity;
import android.content.pm.PackageManager;
import androidx.activity.result.ActivityResultLauncher;
import androidx.camera.lifecycle.ProcessCameraProvider;
import androidx.core.content.ContextCompat;
import com.google.common.util.concurrent.ListenableFuture;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.Map;
import java.util.function.Consumer;

/**
 * What a take is recorded with and made into a video by, for Rust ({@code neue-takes/src/phone.rs}), as Kotlin's {@code
 * Capture.android.kt} has it: the cameras ({@link TakeCamera}), the microphones ({@link TakeMicrophone}) and the phone's own
 * encoder ({@link TakeVideo}). Each thing asked has a number and is answered by it. A camera and a microphone are asked for the
 * first time one opens, and never before. All of this class runs on the main thread.
 */
final class Takes {
    static final String TAG = "NeueTakes";

    /** What Rust is told ({@code phone.rs}'s {@code told}). */
    static final int NAMES = 0;
    static final int OPEN = 1;
    static final int FAILED = 2;
    static final int STALLS = 3;
    static final int GONE = 4;
    static final int SIZE = 5;
    static final int DONE = 6;
    static final int RELEASED = 7;
    static final int SILENCED = 8;

    /**
     * The walk's alone, in a debug build: in place of what the camera sees and the microphone hears, a flash and a click at the same moment
     * every two seconds, by which the two are held together in the video.
     */
    static volatile boolean beats;

    /** Whether the moment {@code nanos} is within {@code lasts} of a beat's beginning, both in nanoseconds. */
    static boolean beat(long nanos, long lasts) {
        return Math.floorMod(nanos, 2_000_000_000L) < lasts;
    }

    /** What waits for the person's word on a permission. */
    private static final class Waiting {
        final long number;
        final String permission;
        final Runnable then;

        Waiting(long number, String permission, Runnable then) {
            this.number = number;
            this.permission = permission;
            this.then = then;
        }
    }

    private final Activity activity;
    private final ActivityResultLauncher<String> permission;
    /** What is open or on its way, by its number, and how it is let go of. */
    private final Map<Long, Runnable> held = new HashMap<>();
    /** Android asks one thing at a time: a take that wants both the camera and the microphone asks for one after the other. */
    private final ArrayDeque<Waiting> waiting = new ArrayDeque<>();
    /** The permission being asked for; null for none. */
    private String asking;

    /** {@code permission} asks the person, and answers through {@link #allowed}. */
    Takes(Activity activity, ActivityResultLauncher<String> permission) {
        this.activity = activity;
        this.permission = permission;
    }

    static void tell(long number, int kind, int value, String words) {
        Rust.takes(number, kind, value, words);
    }

    static String why(Throwable e) {
        String said = words(e);
        return said != null ? said : "it gave no reason";
    }

    /**
     * What an error says of itself, or null ({@code TakeNames.words}). The name of its class is no word for a person, nor is that of the error
     * it was made from, which stands in its message where it was given none.
     */
    static String words(Throwable e) {
        String said = e.getMessage() == null ? "" : e.getMessage().trim();
        Throwable cause = e.getCause();
        if (cause != null && said.equals(cause.toString().trim())) {
            return words(cause);
        }
        return said.isEmpty() ? null : said;
    }

    /** {@code first} is what, its number and its figures; {@code words} a device's name, or a video's file. */
    void ask(String first, String words) {
        String[] asked = first.split(" ");
        long number = Long.parseLong(asked[1]);
        try {
            switch (asked[0]) {
                case "cameras":
                    cameras(number);
                    break;
                case "microphones":
                    tell(number, NAMES, 0, String.join("\n", TakeMicrophone.named(activity).keySet()));
                    break;
                case "camera":
                    held.put(number, () -> {});
                    once(number, Manifest.permission.CAMERA, () -> camera(number, words));
                    break;
                case "microphone":
                    held.put(number, () -> {});
                    once(number, Manifest.permission.RECORD_AUDIO, () -> microphone(number, words));
                    break;
                case "close":
                    close(number);
                    break;
                case "size":
                    size(number, Integer.parseInt(asked[2]), Integer.parseInt(asked[3]));
                    break;
                case "video":
                    new TakeVideo(number, words, asked).start();
                    break;
                default:
                    Say.line(TAG, "nothing is asked by " + asked[0]);
            }
        } catch (RuntimeException e) {
            Say.line(TAG, asked[0] + " " + number + " failed: " + e);
            held.remove(number);
            tell(number, FAILED, 0, why(e));
        }
    }

    // ---- asked for the first time --------------------------------------------------------------------------------------

    private void once(long number, String wanted, Runnable then) {
        if (activity.checkSelfPermission(wanted) == PackageManager.PERMISSION_GRANTED) {
            then.run();
            return;
        }
        waiting.add(new Waiting(number, wanted, then));
        askNext();
    }

    private void askNext() {
        // One let go of meanwhile is not asked for.
        while (!waiting.isEmpty() && !held.containsKey(waiting.peek().number)) {
            waiting.remove();
        }
        if (asking == null && !waiting.isEmpty()) {
            asking = waiting.peek().permission;
            permission.launch(asking);
        }
    }

    /** What the person said of the one asked for. */
    void allowed(boolean yes) {
        String was = asking;
        asking = null;
        Say.line(TAG, was + (yes ? " was allowed" : " was not allowed"));
        for (Waiting one : waiting.toArray(new Waiting[0])) {
            if (!one.permission.equals(was)) {
                continue;
            }
            waiting.remove(one);
            if (!held.containsKey(one.number)) {
                continue;
            }
            if (yes) {
                one.then.run();
            } else {
                held.remove(one.number);
                tell(one.number, FAILED, 0, refused(was));
            }
        }
        askNext();
    }

    private String refused(String what) {
        String where = " Allow it in Settings \u203a Apps \u203a " + activity.getApplicationInfo().loadLabel(activity.getPackageManager())
                + " \u203a Permissions";
        return Manifest.permission.CAMERA.equals(what)
                ? "The camera was not allowed." + where + " to record yourself."
                : "The microphone was not allowed." + where + ".";
    }

    // ---- the devices ---------------------------------------------------------------------------------------------------

    /** CameraX, once it is ready; {@code none} when the device has no camera service to give one. */
    private void provider(Consumer<ProcessCameraProvider> ready, Consumer<String> none) {
        ListenableFuture<ProcessCameraProvider> coming = ProcessCameraProvider.getInstance(activity.getApplicationContext());
        coming.addListener(() -> {
            ProcessCameraProvider provider;
            try {
                provider = coming.get();
            } catch (Exception e) {
                if (e instanceof InterruptedException) {
                    Thread.currentThread().interrupt();
                }
                Say.line(TAG, "no cameras: " + e);
                none.accept("No camera was found");
                return;
            }
            try {
                ready.accept(provider);
            } catch (RuntimeException e) {
                Say.line(TAG, "the camera failed: " + e);
                none.accept(why(e));
            }
        }, ContextCompat.getMainExecutor(activity));
    }

    private void cameras(long number) {
        provider(provider -> tell(number, NAMES, 0, String.join("\n", TakeCamera.named(provider).keySet())),
                none -> tell(number, NAMES, 0, ""));
    }

    private void camera(long number, String name) {
        provider(provider -> {
            if (!held.containsKey(number)) {
                return;
            }
            TakeCamera camera = new TakeCamera(activity.getApplicationContext(), number, provider);
            held.put(number, camera::close);
            tell(number, OPEN, 0, camera.open(name));
            Say.line(TAG, "camera " + number + " is open");
        }, why -> {
            Runnable was = held.remove(number);
            if (was != null) {
                was.run();
                tell(number, FAILED, 0, why);
            }
        });
    }

    private void microphone(long number, String name) {
        TakeMicrophone microphone = TakeMicrophone.open(activity, number, name);
        if (microphone == null) {
            held.remove(number);
            tell(number, FAILED, 0, "The microphone would not open");
            return;
        }
        held.put(number, microphone::close);
        microphone.start();
        Say.line(TAG, "microphone " + number + " is open");
    }

    private void close(long number) {
        Runnable was = held.remove(number);
        if (was != null) {
            was.run();
            Say.line(TAG, number + " was let go of");
        }
    }

    /** Looking an encoder's sizes up takes a moment, so it is done off this thread. */
    private void size(long number, int width, int height) {
        new Thread(() -> {
            int[] size;
            try {
                size = TakeVideo.size(width, height);
            } catch (RuntimeException e) {
                size = new int[] {width, height};
            }
            tell(number, SIZE, 0, size[0] + " " + size[1]);
        }, "a video's size").start();
    }

    /** The activity goes: every camera and microphone is let go of. A video is the app's, and is made to its end. */
    void close() {
        for (long number : new ArrayList<>(held.keySet())) {
            Runnable was = held.remove(number);
            if (was != null) {
                was.run();
            }
            tell(number, GONE, 0, "the app was closed");
        }
        waiting.clear();
    }
}
