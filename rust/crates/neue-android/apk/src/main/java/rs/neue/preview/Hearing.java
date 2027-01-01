package rs.neue.preview;

import android.Manifest;
import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.speech.RecognitionListener;
import android.speech.RecognizerIntent;
import android.speech.SpeechRecognizer;
import android.speech.tts.TextToSpeech;
import android.speech.tts.UtteranceProgressListener;
import java.util.ArrayList;
import java.util.Arrays;

/**
 * The phone's own recogniser and its own voice, for Rust ({@code src/voice.rs}), as Kotlin's {@code Voice.android.kt} asks
 * them: on the device where it has one (Android 12 and later) that knows the person's language, the words live as they come. The microphone is asked for the
 * first time somebody speaks, and never before. Everything here runs on the main thread, one listening at a time; each is told
 * by its number, so what comes late is nobody's.
 */
final class Hearing {
    private static final String TAG = "NeueVoice";

    /** What Rust is told ({@code src/voice.rs}'s {@code told}). */
    private static final int LISTENS = 0;
    private static final int REFUSED = 1;
    private static final int DECIBELS = 2;
    private static final int PARTIAL = 3;
    private static final int END_OF_SPEECH = 4;
    private static final int WORDS = 5;
    private static final int ERROR = 6;
    private static final int DONE_READING = 7;

    /** A command's pause, in milliseconds: the finger's lift ends it, so a pause must not (recognisers that honour it). */
    private static final long PAUSE = 6_000L;
    /** How long the app may be out of sight before the microphone is let go of. */
    private static final long LEAVES_MS = 500L;

    private final Handler later = new Handler(Looper.getMainLooper());
    private final Runnable leaves = this::away;
    private final Activity activity;
    /** Asks the person for the microphone, and answers through {@link #allowed}. */
    private final Runnable askMicrophone;
    /** The listening wanted now; 0 for none. */
    private long current;
    private boolean command;
    private String[] hints = new String[0];
    private boolean asking;
    private SpeechRecognizer recognizer;
    /** The listening was asked to stop: nothing begins again for it. */
    private boolean stopped;
    /** The recogniser on the device has not the person's language: the phone's ordinary one is asked from then on (B1647). */
    private boolean ordinary;

    private TextToSpeech voice;
    private boolean voiceReady;
    /** What waits for the voice to be ready: a number, a pace and the words. */
    private long waitingNumber;
    private float waitingRate;
    private String waitingWords;

    Hearing(Activity activity, Runnable askMicrophone) {
        this.activity = activity;
        this.askMicrophone = askMicrophone;
    }

    /** Whether the phone has a recogniser at all. */
    static boolean there(Activity activity) {
        try {
            return SpeechRecognizer.isRecognitionAvailable(activity);
        } catch (RuntimeException e) {
            return false;
        }
    }

    /** {@code first} is a number and {@code command} or {@code words}; {@code second} the words likely to be said, a line each. */
    void listen(String first, String second) {
        end();
        String[] asked = first.split(" ");
        current = Long.parseLong(asked[0]);
        command = "command".equals(asked[1]);
        stopped = false;
        hints = second.isEmpty() ? new String[0] : second.split("\n");
        if (activity.checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) {
            begin();
        } else if (!asking) {
            asking = true;
            askMicrophone.run();
        }
    }

    /** What the person said of the microphone. A listening let go of meanwhile is not begun. */
    void allowed(boolean yes) {
        asking = false;
        Say.line(TAG, "the microphone was " + (yes ? "allowed" : "not allowed"));
        if (current == 0) {
            return;
        }
        if (yes) {
            begin();
        } else {
            tell(current, REFUSED, 0, "");
            current = 0;
        }
    }

    private void begin() {
        long number = current;
        try {
            boolean own = Build.VERSION.SDK_INT >= 31 && !ordinary && SpeechRecognizer.isOnDeviceRecognitionAvailable(activity);
            recognizer = own ? SpeechRecognizer.createOnDeviceSpeechRecognizer(activity)
                    : SpeechRecognizer.createSpeechRecognizer(activity);
            recognizer.setRecognitionListener(new Heard(number, own));
            recognizer.startListening(intent());
            // Whose recogniser it is goes with it: the ordinary one may send what is said to its maker, and the page says so.
            tell(number, LISTENS, own ? 1 : 0, "");
            Say.line(TAG, "listening " + number + (own ? " on the device" : ""));
        } catch (RuntimeException e) {
            Say.line(TAG, "listening " + number + " failed: " + e);
            tell(number, ERROR, SpeechRecognizer.ERROR_CLIENT, "");
            end();
        }
    }

    /** The recogniser on the device said {@code error} for want of the language: the phone's ordinary one listens instead. */
    private void instead(long number, int error) {
        if (number != current) {
            return;
        }
        ordinary = there(activity);
        if (stopped || !ordinary) {
            tell(number, ERROR, error, "");
            return;
        }
        Say.line(TAG, "listening " + number + " has no language on the device: " + error);
        end();
        current = number;
        begin();
    }

    private Intent intent() {
        Intent intent = new Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH);
        intent.putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM);
        intent.putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true);
        intent.putExtra(RecognizerIntent.EXTRA_MAX_RESULTS, 1);
        // The deck's card names, so they come out spelled right (Android 13).
        if (Build.VERSION.SDK_INT >= 33 && hints.length > 0) {
            intent.putStringArrayListExtra(RecognizerIntent.EXTRA_BIASING_STRINGS, new ArrayList<>(Arrays.asList(hints)));
        }
        if (command) {
            intent.putExtra(RecognizerIntent.EXTRA_SPEECH_INPUT_COMPLETE_SILENCE_LENGTH_MILLIS, PAUSE);
            intent.putExtra(RecognizerIntent.EXTRA_SPEECH_INPUT_POSSIBLY_COMPLETE_SILENCE_LENGTH_MILLIS, PAUSE);
            intent.putExtra(RecognizerIntent.EXTRA_PREFER_OFFLINE, true);
        }
        return intent;
    }

    /** It is over, and what was said is still wanted. */
    void stop(String number) {
        if (Long.parseLong(number) == current && recognizer != null) {
            stopped = true;
            recognizer.stopListening();
        }
    }

    /** Nothing of it is wanted. */
    void letGo(String number) {
        if (Long.parseLong(number) == current) {
            end();
        }
    }

    /** The microphone is let go of. */
    private void end() {
        current = 0;
        SpeechRecognizer was = recognizer;
        recognizer = null;
        if (was != null) {
            try {
                was.destroy();
            } catch (RuntimeException e) {
                Say.line(TAG, "the recogniser was gone already: " + e);
            }
        }
    }

    /**
     * The app is in sight, or no longer: nobody holds the microphone from there. A moment is waited, for the system may stop the
     * app and start it again within a few milliseconds while somebody is speaking (as a take waits, {@code takes.rs}).
     */
    void sight(boolean seen) {
        later.removeCallbacks(leaves);
        if (!seen) {
            later.postDelayed(leaves, LEAVES_MS);
        }
    }

    private void away() {
        // One whose microphone is still being asked for waits as well.
        if (current != 0) {
            tell(current, ERROR, SpeechRecognizer.ERROR_NO_MATCH, "");
            end();
        }
    }

    private static void tell(long number, int kind, float value, String words) {
        Rust.heard(number, kind, value, words);
    }

    /** One listening's answers. */
    private final class Heard implements RecognitionListener {
        private final long number;
        private final boolean own;

        Heard(long number, boolean own) {
            this.number = number;
            this.own = own;
        }

        private String first(Bundle results) {
            ArrayList<String> all = results == null ? null
                    : results.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION);
            return all == null || all.isEmpty() || all.get(0) == null ? "" : all.get(0);
        }

        @Override
        public void onReadyForSpeech(Bundle params) {}

        @Override
        public void onBeginningOfSpeech() {}

        @Override
        public void onRmsChanged(float decibels) {
            tell(number, DECIBELS, decibels, "");
        }

        @Override
        public void onBufferReceived(byte[] buffer) {}

        @Override
        public void onEndOfSpeech() {
            tell(number, END_OF_SPEECH, 0, "");
        }

        @Override
        public void onError(int error) {
            Say.line(TAG, "listening " + number + " ended with error " + error);
            if (own && (error == SpeechRecognizer.ERROR_LANGUAGE_NOT_SUPPORTED
                    || error == SpeechRecognizer.ERROR_LANGUAGE_UNAVAILABLE)) {
                // From the next turn of this thread: a recogniser is not put away from inside its own answer.
                later.post(() -> instead(number, error));
                return;
            }
            tell(number, ERROR, error, "");
        }

        @Override
        public void onResults(Bundle results) {
            tell(number, WORDS, 0, first(results));
        }

        @Override
        public void onPartialResults(Bundle results) {
            tell(number, PARTIAL, 0, first(results));
        }

        @Override
        public void onEvent(int type, Bundle params) {}
    }

    // ---- reading aloud -------------------------------------------------------------------------------------------

    /** {@code first} is a number and a pace; {@code words} what is read, in place of whatever is being read. */
    void read(String first, String words) {
        String[] asked = first.split(" ");
        long number = Long.parseLong(asked[0]);
        float rate = Float.parseFloat(asked[1]);
        if (voice != null && voiceReady) {
            say(number, rate, words);
            return;
        }
        // One that waits already is replaced, as one being read is.
        doneWaiting();
        waitingNumber = number;
        waitingRate = rate;
        waitingWords = words;
        if (voice == null) {
            // Heard at the main thread's next turn, never at once: where no engine will start, Android tells of it from inside this
            // constructor, and the voice that is not ready would then be kept, and every reading after it wait for it (B1637).
            voice = new TextToSpeech(activity.getApplicationContext(), status -> later.post(() -> ready(status)));
        }
    }

    private void ready(int status) {
        voiceReady = status == TextToSpeech.SUCCESS;
        if (!voiceReady) {
            Say.line(TAG, "the phone's voice did not start: " + status);
            // Tried again the next time.
            voice = null;
            doneWaiting();
            return;
        }
        if (voice == null || waitingWords == null) {
            return;
        }
        long number = waitingNumber;
        String words = waitingWords;
        waitingWords = null;
        say(number, waitingRate, words);
    }

    private void doneWaiting() {
        if (waitingWords != null) {
            waitingWords = null;
            tell(waitingNumber, DONE_READING, 0, "");
        }
    }

    private void say(long number, float rate, String words) {
        voice.setOnUtteranceProgressListener(new UtteranceProgressListener() {
            private void done(String id) {
                tell(Long.parseLong(id), DONE_READING, 0, "");
            }

            @Override
            public void onStart(String id) {}

            @Override
            public void onDone(String id) {
                done(id);
            }

            @Override
            public void onError(String id) {
                done(id);
            }

            @Override
            public void onStop(String id, boolean interrupted) {
                done(id);
            }
        });
        voice.setSpeechRate(rate);
        // Words it will not take are said to be read: it calls nobody for them.
        if (voice.speak(words, TextToSpeech.QUEUE_FLUSH, null, Long.toString(number)) != TextToSpeech.SUCCESS) {
            Say.line(TAG, "reading " + number + " was refused");
            tell(number, DONE_READING, 0, "");
        }
    }

    /** Whatever is being read stops. */
    void hush() {
        doneWaiting();
        if (voice != null && voiceReady) {
            voice.stop();
        }
    }

    /** The activity goes: nothing listens and nothing reads. */
    void close() {
        later.removeCallbacks(leaves);
        away();
        end();
        hush();
        if (voice != null) {
            voice.shutdown();
            voice = null;
            voiceReady = false;
        }
    }
}
