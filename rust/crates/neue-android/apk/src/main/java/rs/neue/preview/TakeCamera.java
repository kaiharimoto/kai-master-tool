package rs.neue.preview;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.hardware.display.DisplayManager;
import android.os.Handler;
import android.os.Looper;
import android.util.Size;
import android.view.Display;
import androidx.camera.core.Camera;
import androidx.camera.core.CameraInfo;
import androidx.camera.core.CameraSelector;
import androidx.camera.core.CameraState;
import androidx.camera.core.ImageAnalysis;
import androidx.camera.core.ImageProxy;
import androidx.camera.core.resolutionselector.AspectRatioStrategy;
import androidx.camera.core.resolutionselector.ResolutionSelector;
import androidx.camera.core.resolutionselector.ResolutionStrategy;
import androidx.camera.lifecycle.ProcessCameraProvider;
import androidx.lifecycle.Lifecycle;
import androidx.lifecycle.LifecycleOwner;
import androidx.lifecycle.LifecycleRegistry;
import java.io.ByteArrayOutputStream;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * A camera on a phone or tablet, as Kotlin's {@code CameraXCamera} opens it: its pictures turned upright for the screen as it
 * stands, the newest only, each handed to Rust as a JPEG, which shows it and writes it into the take. It is bound to a life of
 * its own, so a dialog over the activity or a turn of the screen does not close it.
 */
final class TakeCamera implements LifecycleOwner {
    /** Sharp in a camera's zone of a full HD video at about 50 KB a picture. */
    private static final int QUALITY = 82;
    /** Fills any camera's zone of a full HD video. */
    private static final Size SIZE = new Size(1280, 720);

    private final LifecycleRegistry life = new LifecycleRegistry(this);
    private final long number;
    private final ProcessCameraProvider provider;
    private final DisplayManager displays;
    private final ExecutorService pictures = Executors.newSingleThreadExecutor(work -> new Thread(work, "the camera"));
    private ImageAnalysis analysis;

    // The pictures' own thread's.
    private Bitmap bitmap;
    private ByteBuffer tight;
    private final Jpeg jpeg = new Jpeg();

    /** The display turning turns the camera's pictures with it. */
    private final DisplayManager.DisplayListener turns = new DisplayManager.DisplayListener() {
        @Override
        public void onDisplayAdded(int display) {}

        @Override
        public void onDisplayRemoved(int display) {}

        @Override
        public void onDisplayChanged(int display) {
            if (display == Display.DEFAULT_DISPLAY && analysis != null) {
                analysis.setTargetRotation(rotation());
            }
        }
    };

    /** A stream whose bytes are read where they are. */
    private static final class Jpeg extends ByteArrayOutputStream {
        Jpeg() {
            super(256 * 1024);
        }

        byte[] bytes() {
            return buf;
        }
    }

    TakeCamera(Context context, long number, ProcessCameraProvider provider) {
        this.number = number;
        this.provider = provider;
        displays = context.getSystemService(DisplayManager.class);
    }

    @Override
    public Lifecycle getLifecycle() {
        return life;
    }

    private int rotation() {
        return displays.getDisplay(Display.DEFAULT_DISPLAY).getRotation();
    }

    private static int order(int facing) {
        return facing == CameraSelector.LENS_FACING_FRONT ? 0 : facing == CameraSelector.LENS_FACING_BACK ? 1 : 2;
    }

    /** The cameras here, named for a person: the front first, who records themself, then the back, then any other. */
    static Map<String, CameraInfo> named(ProcessCameraProvider provider) {
        List<CameraInfo> all = new ArrayList<>(provider.getAvailableCameraInfos());
        all.sort((a, b) -> Integer.compare(order(a.getLensFacing()), order(b.getLensFacing())));
        String[] kinds = {"Front camera", "Back camera", "External camera"};
        int[] seen = new int[kinds.length];
        Map<String, CameraInfo> named = new LinkedHashMap<>();
        for (CameraInfo info : all) {
            int kind = order(info.getLensFacing());
            seen[kind]++;
            named.put(seen[kind] == 1 ? kinds[kind] : kinds[kind] + " " + seen[kind], info);
        }
        return named;
    }

    /** The one called {@code name}, else the first, opened; its name. Whoever asked closes it, whatever comes of this. */
    String open(String name) {
        Map<String, CameraInfo> all = named(provider);
        if (all.isEmpty()) {
            throw new IllegalStateException("No camera was found");
        }
        String chosen = all.containsKey(name) ? name : all.keySet().iterator().next();
        try {
            ResolutionSelector size = new ResolutionSelector.Builder()
                    .setAspectRatioStrategy(AspectRatioStrategy.RATIO_16_9_FALLBACK_AUTO_STRATEGY)
                    .setResolutionStrategy(new ResolutionStrategy(SIZE,
                            ResolutionStrategy.FALLBACK_RULE_CLOSEST_LOWER_THEN_HIGHER))
                    .build();
            ImageAnalysis takes = new ImageAnalysis.Builder()
                    .setOutputImageFormat(ImageAnalysis.OUTPUT_IMAGE_FORMAT_RGBA_8888)
                    .setOutputImageRotationEnabled(true)
                    .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                    .setResolutionSelector(size)
                    .setTargetRotation(rotation())
                    .build();
            takes.setAnalyzer(pictures, this::picture);
            analysis = takes;
            life.setCurrentState(Lifecycle.State.RESUMED);
            Camera camera = provider.bindToLifecycle(this, all.get(chosen).getCameraSelector(), takes);
            displays.registerDisplayListener(turns, new Handler(Looper.getMainLooper()));
            camera.getCameraInfo().getCameraState().observe(this, state -> {
                if (state.getError() != null) {
                    Takes.tell(number, Takes.STALLS, 0, words(state.getError().getCode()));
                }
            });
        } catch (RuntimeException e) {
            Say.line(Takes.TAG, "a camera would not open: " + e);
            throw new IllegalStateException(chosen + " would not open: " + Takes.why(e), e);
        }
        return chosen;
    }

    /** The last fault of a picture that was logged. */
    private String logged;

    /** On the pictures' own thread. */
    private void picture(ImageProxy proxy) {
        long now = System.nanoTime();
        try {
            ImageProxy.PlaneProxy plane = proxy.getPlanes()[0];
            int width = proxy.getWidth();
            int height = proxy.getHeight();
            if (bitmap == null || bitmap.getWidth() != width || bitmap.getHeight() != height) {
                bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888);
            }
            ByteBuffer from = plane.getBuffer();
            from.rewind();
            if (plane.getRowStride() == width * 4 && plane.getPixelStride() == 4) {
                bitmap.copyPixelsFromBuffer(from);
            } else {
                bitmap.copyPixelsFromBuffer(tight(from, plane.getRowStride(), width, height));
            }
            if (Takes.beats) {
                bitmap.eraseColor(Takes.beat(now, 200_000_000L) ? Color.WHITE : Color.BLACK);
            }
            jpeg.reset();
            if (!bitmap.compress(Bitmap.CompressFormat.JPEG, QUALITY, jpeg)) {
                throw new IllegalStateException("it would not encode");
            }
            Rust.picture(number, jpeg.bytes(), jpeg.size(), proxy.getImageInfo().getTimestamp());
        } catch (RuntimeException e) {
            // One that comes again at every picture is in the log once.
            if (!e.toString().equals(logged)) {
                logged = e.toString();
                Say.line(Takes.TAG, "camera " + number + "'s picture: " + logged);
            }
            Takes.tell(number, Takes.STALLS, 0, "The camera's picture: " + Takes.why(e));
        } finally {
            proxy.close();
        }
    }

    /** Rows padded past the picture's width, copied without what pads them. */
    private ByteBuffer tight(ByteBuffer from, int stride, int width, int height) {
        if (tight == null || tight.capacity() != width * height * 4) {
            tight = ByteBuffer.allocateDirect(width * height * 4);
        }
        tight.clear();
        byte[] row = new byte[width * 4];
        for (int y = 0; y < height; y++) {
            from.position(y * stride);
            from.get(row, 0, Math.min(row.length, from.remaining()));
            tight.put(row);
        }
        tight.rewind();
        return tight;
    }

    /** What CameraX's error means for the person. */
    private static String words(int code) {
        switch (code) {
            case CameraState.ERROR_CAMERA_IN_USE:
                return "Another app is using the camera";
            case CameraState.ERROR_MAX_CAMERAS_IN_USE:
                return "Too many cameras are open: close the other app using one";
            case CameraState.ERROR_CAMERA_DISABLED:
                return "The camera is turned off on this device (its privacy setting, or the device's policy)";
            case CameraState.ERROR_DO_NOT_DISTURB_MODE_ENABLED:
                return "Do Not Disturb keeps the camera closed";
            case CameraState.ERROR_STREAM_CONFIG:
                return "The camera could not give pictures of this size";
            case CameraState.ERROR_OTHER_RECOVERABLE_ERROR:
                return "The camera stopped for a moment; it comes back by itself";
            default:
                return "The camera stopped";
        }
    }

    /** On the main thread: the camera let go of, whether it opened or not. */
    void close() {
        displays.unregisterDisplayListener(turns);
        if (analysis != null) {
            analysis.clearAnalyzer();
            provider.unbind(analysis);
            analysis = null;
        }
        // A life that never began cannot end.
        if (life.getCurrentState().isAtLeast(Lifecycle.State.CREATED)) {
            life.setCurrentState(Lifecycle.State.DESTROYED);
        }
        pictures.shutdown();
    }
}
