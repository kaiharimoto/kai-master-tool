package rs.neue.preview;

import android.annotation.SuppressLint;
import android.content.Context;
import android.media.AudioDeviceInfo;
import android.media.AudioFormat;
import android.media.AudioManager;
import android.media.AudioRecord;
import android.media.AudioRecordingConfiguration;
import android.media.MediaRecorder;
import android.os.Build;
import androidx.annotation.RequiresApi;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * A microphone on a phone or tablet, as Kotlin's {@code PhoneMic} opens it: one channel of 16 bits at 48,000 a second, else at
 * 44,100, read on a thread of its own and handed to Rust, which shows how loud it is and writes it into the take.
 */
final class TakeMicrophone {
    private static final String BUILT_IN = "This device's microphone";
    /** The video's own first. */
    private static final int[] RATES = {48_000, 44_100};

    private final long number;
    private final String name;
    private final AudioRecord record;
    private final int rate;
    private final Thread thread = new Thread(this::read, "the microphone");
    private volatile boolean running = true;
    /** What Android tells of who has the microphone, until it is taken back: a recorder released does not take it back by itself. */
    private volatile AudioManager.AudioRecordingCallback watching;

    private TakeMicrophone(long number, String name, AudioRecord record, int rate) {
        this.number = number;
        this.name = name;
        this.record = record;
        this.rate = rate;
    }

    /** One plugged in that a take can be recorded by. Bluetooth's needs a call's link, so it is left out. */
    private static boolean plugged(int type) {
        return type == AudioDeviceInfo.TYPE_WIRED_HEADSET || type == AudioDeviceInfo.TYPE_USB_DEVICE
                || type == AudioDeviceInfo.TYPE_USB_HEADSET;
    }

    /** The microphones here by name, the device's own first, which has no device named for it. */
    static Map<String, AudioDeviceInfo> named(Context context) {
        Map<String, AudioDeviceInfo> named = new LinkedHashMap<>();
        named.put(BUILT_IN, null);
        AudioManager manager = context.getSystemService(AudioManager.class);
        for (AudioDeviceInfo device : manager.getDevices(AudioManager.GET_DEVICES_INPUTS)) {
            if (plugged(device.getType())) {
                CharSequence product = device.getProductName();
                String own = product == null ? "" : product.toString().trim();
                String kind = device.getType() == AudioDeviceInfo.TYPE_WIRED_HEADSET ? "headset" : "USB";
                named.putIfAbsent((own.isEmpty() ? "Microphone" : own) + " \u00b7 " + kind, device);
            }
        }
        return named;
    }

    /** The one called {@code name}, else the device's own; null when none opens. RECORD_AUDIO is held already. */
    @SuppressLint("MissingPermission")
    static TakeMicrophone open(Context context, long number, String name) {
        Map<String, AudioDeviceInfo> all = named(context);
        String chosen = all.containsKey(name) ? name : BUILT_IN;
        for (int rate : RATES) {
            int least = AudioRecord.getMinBufferSize(rate, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT);
            if (least <= 0) {
                continue;
            }
            AudioRecord record;
            try {
                record = new AudioRecord(MediaRecorder.AudioSource.MIC, rate, AudioFormat.CHANNEL_IN_MONO,
                        AudioFormat.ENCODING_PCM_16BIT, Math.max(least * 2, rate / 5 * 2));
            } catch (RuntimeException e) {
                continue;
            }
            if (record.getState() != AudioRecord.STATE_INITIALIZED) {
                record.release();
                continue;
            }
            if (all.get(chosen) != null) {
                record.setPreferredDevice(all.get(chosen));
            }
            return new TakeMicrophone(number, chosen, record, rate);
        }
        return null;
    }

    void start() {
        thread.start();
    }

    private void read() {
        try {
            record.startRecording();
            if (record.getRecordingState() != AudioRecord.RECORDSTATE_RECORDING) {
                Takes.tell(number, Takes.FAILED, 0, "The microphone would not start");
                return;
            }
            Takes.tell(number, Takes.OPEN, rate, name);
            if (Build.VERSION.SDK_INT >= 29) {
                watch();
            }
            short[] piece = new short[rate / 25];
            while (running) {
                int read = record.read(piece, 0, piece.length);
                if (read < 0) {
                    if (running) {
                        Takes.tell(number, Takes.GONE, 0, String.valueOf(read));
                    }
                    return;
                }
                if (Takes.beats) {
                    long now = System.nanoTime();
                    for (int at = 0; at < read; at++) {
                        boolean clicks = Takes.beat(now - (read - at) * 1_000_000_000L / rate, 20_000_000L);
                        piece[at] = (short) (!clicks ? 0 : at % 16 < 8 ? 20_000 : -20_000);
                    }
                }
                if (read > 0) {
                    Rust.samples(number, piece, read);
                }
            }
        } catch (RuntimeException e) {
            // A recorder stopped under its read is one let go of.
            if (running) {
                Say.line(Takes.TAG, "microphone " + number + " stopped: " + e);
                Takes.tell(number, Takes.GONE, 0, Takes.why(e));
            }
        }
    }

    /** Android gives an app silence while another has the microphone, and says so (Android 10 on); before, it cannot be known. */
    @RequiresApi(29)
    private void watch() {
        AudioManager.AudioRecordingCallback own = new AudioManager.AudioRecordingCallback() {
            @Override
            public void onRecordingConfigChanged(List<AudioRecordingConfiguration> configs) {
                for (AudioRecordingConfiguration config : configs) {
                    if (config.getClientAudioSessionId() == record.getAudioSessionId()) {
                        silenced(config);
                    }
                }
            }
        };
        record.registerAudioRecordingCallback(Runnable::run, own);
        watching = own;
        AudioRecordingConfiguration now = record.getActiveRecordingConfiguration();
        if (now != null) {
            silenced(now);
        }
    }

    @RequiresApi(29)
    private void unwatch() {
        AudioManager.AudioRecordingCallback own = watching;
        watching = null;
        if (own != null) {
            try {
                record.unregisterAudioRecordingCallback(own);
            } catch (RuntimeException e) {
                Say.line(Takes.TAG, "the microphone was watched no more already: " + e);
            }
        }
    }

    @RequiresApi(29)
    private void silenced(AudioRecordingConfiguration config) {
        if (running) {
            Takes.tell(number, Takes.SILENCED, config.isClientSilenced() ? 1 : 0, "");
        }
    }

    /** The read ends once the recorder stops, and only then is it released: that is waited for on a thread of its own. */
    void close() {
        running = false;
        new Thread(() -> {
            try {
                record.stop();
            } catch (RuntimeException e) {
                Say.line(Takes.TAG, "the microphone had stopped already: " + e);
            }
            try {
                thread.join(1_000);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            }
            if (Build.VERSION.SDK_INT >= 29) {
                unwatch();
            }
            record.release();
        }, "the microphone is let go of").start();
    }
}
