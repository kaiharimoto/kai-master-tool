package rs.neue.preview;

import android.app.Activity;
import android.content.Context;
import android.hardware.Sensor;
import android.hardware.SensorEvent;
import android.hardware.SensorEventListener;
import android.hardware.SensorManager;
import android.view.Display;

/**
 * The phone's sensors for the card shown alone (docs/rust/R5.md, R5.3), as Kotlin's {@code rememberCompanionTilt} listens
 * to them: the fused rotation vector where the phone has one and it registers, else gravity, else the accelerometer. No
 * permission is asked for any of them. It listens only while such a face is on show and the activity is in front; each
 * reading goes to Rust, which filters it and draws only when the face moved ({@code src/lean.rs}).
 */
final class Tilt implements SensorEventListener {
    private static final String TAG = "NeueTilt";

    private final Activity activity;
    private final SensorManager manager;
    private final float[] matrix = new float[9];
    private boolean wanted;
    private boolean light;
    private boolean front;
    private boolean listening;

    Tilt(Activity activity) {
        this.activity = activity;
        this.manager = (SensorManager) activity.getSystemService(Context.SENSOR_SERVICE);
    }

    /**
     * A face that leans is on show, or cards whose light follows the hand, or neither any longer. The light is read off
     * gravity alone, as {@code rememberDeviceTilt} reads it.
     */
    void want(boolean on, boolean light) {
        if (listening && light != this.light) {
            wanted = false;
            follow();
        }
        this.light = light;
        wanted = on;
        follow();
    }

    /** The activity is in front (resumed), or no longer is. */
    void front(boolean on) {
        front = on;
        follow();
    }

    private void follow() {
        boolean listen = wanted && front && manager != null;
        if (listen == listening) {
            return;
        }
        if (!listen) {
            listening = false;
            manager.unregisterListener(this);
            Rust.tiltEnds();
            Say.line(TAG, "the sensors let go of");
            return;
        }
        Rust.tiltBegins();
        listening = !light && register(Sensor.TYPE_GAME_ROTATION_VECTOR) || register(Sensor.TYPE_GRAVITY)
                || register(Sensor.TYPE_ACCELEROMETER);
        if (!listening) {
            Say.line(TAG, "no sensor to lean by");
            Rust.tiltEnds();
        }
    }

    private boolean register(int type) {
        Sensor sensor = manager.getDefaultSensor(type);
        if (sensor == null || !manager.registerListener(this, sensor, SensorManager.SENSOR_DELAY_GAME)) {
            return false;
        }
        Say.line(TAG, "listening to " + sensor.getStringType());
        return true;
    }

    /** Quarter turns of the screen from how the device is held upright ({@code view.display.rotation}). */
    private int turns() {
        Display display = activity.getWindow().getDecorView().getDisplay();
        return display != null ? display.getRotation() : 0;
    }

    @Override
    public void onSensorChanged(SensorEvent event) {
        if (!listening) {
            return;
        }
        if (event.sensor.getType() == Sensor.TYPE_GAME_ROTATION_VECTOR) {
            SensorManager.getRotationMatrixFromVector(matrix, event.values);
            Rust.turned(matrix, turns(), event.timestamp);
        } else {
            Rust.tipped(event.values[0], event.values[1], event.values[2], turns(), event.timestamp);
        }
    }

    @Override
    public void onAccuracyChanged(Sensor sensor, int accuracy) {}
}
