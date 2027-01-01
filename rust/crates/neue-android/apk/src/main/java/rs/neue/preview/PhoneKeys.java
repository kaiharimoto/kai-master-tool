package rs.neue.preview;

import android.Manifest;
import android.app.Activity;
import android.app.KeyguardManager;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.hardware.biometrics.BiometricManager;
import android.hardware.biometrics.BiometricPrompt;
import android.os.Build;
import android.os.CancellationSignal;
import android.os.Handler;
import android.os.Looper;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyPermanentlyInvalidatedException;
import android.security.keystore.KeyProperties;
import androidx.activity.ComponentActivity;
import androidx.activity.result.ActivityResultLauncher;
import androidx.activity.result.contract.ActivityResultContracts;
import java.lang.ref.WeakReference;
import java.security.GeneralSecurityException;
import java.security.Key;
import java.security.KeyPairGenerator;
import java.security.KeyStore;
import java.security.PrivateKey;
import java.security.Signature;
import java.security.cert.Certificate;
import java.security.spec.ECGenParameterSpec;
import java.util.HashSet;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.Executor;
import javax.security.auth.x500.X500Principal;

/**
 * The phone's two keys for the remote and the owner's own prompt before every approval ({@code PhoneKeys.kt},
 * {@code ApprovalPrompt.kt}; docs/phases/O.md §10.2), both kept in the AndroidKeyStore and never out of it:
 *
 * <ul>
 *   <li>the TLS key, whose certificate the Keystore makes itself, shown to the desk on every connection;
 *   <li>the approval key, which signs a yes only after the phone's owner unlocked it, guarded as Rust's
 *       {@code ApprovalKeyPlan} says for this phone. A phone with no screen lock gets none, and cannot pair.
 * </ul>
 *
 * What Rust asks ({@code src/remote_keys.rs}) is asked on a thread of its own; a prompt is shown on the main one and
 * answered through {@link Rust#approved}. The words a person reads are Rust's: only what the system says is handed over.
 */
final class PhoneKeys {
    private static final String STORE = "AndroidKeyStore";
    private static final String TLS = "neue.remote.tls";
    private static final String APPROVAL = "neue.remote.approval";
    private static final String TITLE = "Approve on the desk";

    /** {@code ApprovalKeyPlan}'s names, as Rust hands them. */
    private static final String PER_USE_ANY = "PER_USE_ANY";
    private static final String PER_USE_BIOMETRIC = "PER_USE_BIOMETRIC";
    private static final String CREDENTIAL_WINDOW = "CREDENTIAL_WINDOW";

    /** How an approval ended ({@code src/approvals.rs}'s {@code outcome}). */
    private static final int SIGNED = 0;
    private static final int SAID_NO = 1;
    private static final int PROMPT_ERROR = 2;
    private static final int NOT_PAIRED = 3;
    private static final int INVALIDATED = 4;
    private static final int NO_SIGNATURE = 5;
    private static final int NOT_OPEN = 6;
    private static final int NO_LOCK = 7;
    private static final int FAILED = 8;

    /** The app's activity while there is one: the prompts are its own. The main thread's, with what waits. */
    private static WeakReference<ComponentActivity> on = new WeakReference<>(null);
    private static final Set<Long> WAITING = new HashSet<>();

    private PhoneKeys() {}

    /** The activity a prompt is shown over. Whatever waited on another's prompt was not approved: that one goes. */
    static void here(ComponentActivity activity) {
        if (on.get() != activity) {
            letGo();
        }
        on = new WeakReference<>(activity);
    }

    /** It goes, and its prompts with it. */
    static void gone(ComponentActivity activity) {
        if (on.get() == activity) {
            letGo();
            on = new WeakReference<>(null);
        }
    }

    private static void letGo() {
        for (Long ask : new HashSet<>(WAITING)) {
            answer(ask, SAID_NO, "", null);
        }
    }

    /** Whether this phone has a screen lock: 1, 0, or -1 when it cannot say. */
    static int lock(Context context) {
        try {
            KeyguardManager keyguard = context.getSystemService(KeyguardManager.class);
            return keyguard != null && keyguard.isDeviceSecure() ? 1 : 0;
        } catch (RuntimeException e) {
            return -1;
        }
    }

    /** Whether a strong fingerprint or face is enrolled: 1, 0, or -1 when it cannot say. */
    @SuppressWarnings("deprecation")
    static int biometric(Context context) {
        try {
            if (Build.VERSION.SDK_INT < 29) {
                return 0;
            }
            BiometricManager biometrics = context.getSystemService(BiometricManager.class);
            if (biometrics == null) {
                return 0;
            }
            int can = Build.VERSION.SDK_INT >= 30
                    ? biometrics.canAuthenticate(BiometricManager.Authenticators.BIOMETRIC_STRONG)
                    : biometrics.canAuthenticate();
            return can == BiometricManager.BIOMETRIC_SUCCESS ? 1 : 0;
        } catch (RuntimeException e) {
            return -1;
        }
    }

    static int api() {
        return Build.VERSION.SDK_INT;
    }

    /** The desk followed out of sight ({@link DeskFollow}), asked by this class as everything of the remote's is. */
    static void follow(Context context, String title, String line) {
        new Handler(Looper.getMainLooper()).post(() -> askNoticesOnce(context));
        DeskFollow.follow(context, title, line);
    }

    /** Nothing is followed any more. */
    static void letGo(Context context) {
        DeskFollow.letGo(context);
    }

    /** What the desk asks, or that a run ended: one notification a {@code key}. */
    static void notice(Context context, String key, String title, String line) {
        DeskFollow.notice(context, key, title, line);
    }

    /** Ai answered while nobody looked. */
    static void answered(Context context, String title, String line) {
        DeskFollow.answered(context, title, line);
    }

    /**
     * Whether Android shows this app's notifications, and that Ai answered among them. {@code newly}: whether they are off, were on when
     * this was last asked, and nobody was told since; asked so, it is told. One who said no as they were asked for is told nothing.
     */
    static boolean notices(Context context, boolean newly) {
        boolean shown = DeskFollow.shown(context);
        SharedPreferences kept = context.getSharedPreferences("neue.android", Context.MODE_PRIVATE);
        boolean were = kept.getBoolean("noticesShown", false);
        if (shown != were && (shown || newly)) {
            kept.edit().putBoolean("noticesShown", shown).apply();
        }
        return newly ? were && !shown : shown;
    }

    /** The app is looked at again. */
    static void seen(Context context) {
        DeskFollow.seen(context);
    }

    /** Notifications, asked for once (Android 13), the first time a desk is followed or Ai works. Both go on whatever the answer. */
    private static void askNoticesOnce(Context context) {
        ComponentActivity activity = on.get();
        if (Build.VERSION.SDK_INT < 33 || activity == null) {
            return;
        }
        SharedPreferences kept = context.getSharedPreferences("neue.android", Context.MODE_PRIVATE);
        if (!kept.getBoolean("askedNotifications", false)) {
            kept.edit().putBoolean("askedNotifications", true).apply();
            activity.requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, 0);
        }
    }

    private static KeyStore store() throws GeneralSecurityException {
        KeyStore store = KeyStore.getInstance(STORE);
        try {
            store.load(null);
        } catch (java.io.IOException e) {
            throw new GeneralSecurityException(e);
        }
        return store;
    }

    /** Both keys made afresh for a pairing, so that an old desk's pin of them is useless; why not, or null. */
    static String make(String plan) {
        try {
            forget();
            KeyPairGenerator tls = KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_EC, STORE);
            tls.initialize(new KeyGenParameterSpec.Builder(TLS, KeyProperties.PURPOSE_SIGN)
                    .setAlgorithmParameterSpec(new ECGenParameterSpec("secp256r1"))
                    .setDigests(KeyProperties.DIGEST_SHA256, KeyProperties.DIGEST_NONE)
                    .setCertificateSubject(new X500Principal("CN=Neue phone"))
                    .build());
            tls.generateKeyPair();
            KeyPairGenerator approval = KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_EC, STORE);
            approval.initialize(guarded(plan));
            approval.generateKeyPair();
            return null;
        } catch (GeneralSecurityException | RuntimeException e) {
            // Half a pair is none.
            forget();
            return String.valueOf(e.getMessage());
        }
    }

    @SuppressWarnings("deprecation")
    private static KeyGenParameterSpec guarded(String plan) {
        KeyGenParameterSpec.Builder key = new KeyGenParameterSpec.Builder(APPROVAL, KeyProperties.PURPOSE_SIGN)
                .setAlgorithmParameterSpec(new ECGenParameterSpec("secp256r1"))
                .setDigests(KeyProperties.DIGEST_SHA256)
                .setUserAuthenticationRequired(true)
                .setInvalidatedByBiometricEnrollment(true);
        if (PER_USE_ANY.equals(plan) && Build.VERSION.SDK_INT >= 30) {
            key.setUserAuthenticationParameters(0,
                    KeyProperties.AUTH_BIOMETRIC_STRONG | KeyProperties.AUTH_DEVICE_CREDENTIAL);
        } else if (PER_USE_BIOMETRIC.equals(plan)) {
            key.setUserAuthenticationValidityDurationSeconds(-1);
        } else if (CREDENTIAL_WINDOW.equals(plan)) {
            key.setUserAuthenticationValidityDurationSeconds(60);
        } else {
            throw new IllegalStateException("no approval key without a screen lock");
        }
        return key.build();
    }

    /** The approval key's public half, X.509: what the desk pins. */
    static byte[] approvalPublic() {
        Certificate made = certificate(APPROVAL);
        return made == null ? null : made.getPublicKey().getEncoded();
    }

    /** The TLS certificate the Keystore made. */
    static byte[] tlsCertificate() {
        try {
            Certificate made = certificate(TLS);
            return made == null ? null : made.getEncoded();
        } catch (GeneralSecurityException e) {
            return null;
        }
    }

    private static Certificate certificate(String alias) {
        try {
            return store().getCertificate(alias);
        } catch (GeneralSecurityException | RuntimeException e) {
            return null;
        }
    }

    /** A handshake's bytes signed with the TLS key, which asks nobody: it only says which phone this is. */
    static byte[] tlsSign(byte[] data) {
        try {
            Key key = store().getKey(TLS, null);
            if (!(key instanceof PrivateKey)) {
                return null;
            }
            Signature signature = Signature.getInstance("SHA256withECDSA");
            signature.initSign((PrivateKey) key);
            signature.update(data);
            return signature.sign();
        } catch (GeneralSecurityException | RuntimeException e) {
            return null;
        }
    }

    /** Both keys gone: unpaired on this phone. */
    static void forget() {
        for (String alias : new String[] {TLS, APPROVAL}) {
            try {
                KeyStore store = store();
                if (store.containsAlias(alias)) {
                    store.deleteEntry(alias);
                }
            } catch (GeneralSecurityException | RuntimeException e) {
                Say.line("NeueRemote", "a key was not let go of: " + e.getClass().getSimpleName());
            }
        }
    }

    /**
     * {@code data} signed after the owner's yes to {@code words}, which the prompt shows as they are: a prompt of its own
     * every time, never a recent unlock. Answered once through {@link Rust#approved}, a no and a failure too.
     */
    static void approve(long ask, String plan, String words, byte[] data) {
        new Handler(Looper.getMainLooper()).post(() -> {
            WAITING.add(ask);
            try {
                ComponentActivity activity = on.get();
                if (activity == null || activity.isFinishing()) {
                    answer(ask, NOT_OPEN, "", null);
                } else if (CREDENTIAL_WINDOW.equals(plan) || Build.VERSION.SDK_INT < 28) {
                    confirm(activity, ask, words, data);
                } else if (PER_USE_ANY.equals(plan) || PER_USE_BIOMETRIC.equals(plan)) {
                    prompt(activity, ask, words, data);
                } else {
                    answer(ask, NO_LOCK, "", null);
                }
            } catch (RuntimeException e) {
                answer(ask, FAILED, String.valueOf(e.getMessage()), null);
            }
        });
    }

    private static void answer(long ask, int outcome, String words, byte[] signature) {
        // The numbers alone, for a walk that fails: never what was asked, a key or a signature.
        if (WAITING.remove(ask)) {
            Say.line("NeueRemote", "approval prompt: " + outcome);
            Rust.approved(ask, outcome, words, signature);
        }
    }

    /** A signature ready to take the approval's bytes; none, and the ask answered, when the key is gone or wiped. */
    private static Signature begun(long ask) {
        try {
            Key key = store().getKey(APPROVAL, null);
            if (!(key instanceof PrivateKey)) {
                answer(ask, NOT_PAIRED, "", null);
                return null;
            }
            Signature signature = Signature.getInstance("SHA256withECDSA");
            signature.initSign((PrivateKey) key);
            return signature;
        } catch (KeyPermanentlyInvalidatedException e) {
            // A new finger or face wiped it: only a new pairing makes another.
            forget();
            answer(ask, INVALIDATED, "", null);
        } catch (GeneralSecurityException | RuntimeException e) {
            answer(ask, FAILED, String.valueOf(e.getMessage()), null);
        }
        return null;
    }

    private static void sign(long ask, Signature signature, byte[] data) {
        try {
            signature.update(data);
            answer(ask, SIGNED, "", signature.sign());
        } catch (GeneralSecurityException | RuntimeException e) {
            answer(ask, FAILED, String.valueOf(e.getMessage()), null);
        }
    }

    /** Per use: the system's prompt over the key's own signature, which signs inside that yes alone. */
    private static void prompt(Activity activity, long ask, String words, byte[] data) {
        Signature signature = begun(ask);
        if (signature == null) {
            return;
        }
        Executor main = activity.getMainExecutor();
        BiometricPrompt.Builder asked = new BiometricPrompt.Builder(activity).setTitle(TITLE).setDescription(words);
        if (Build.VERSION.SDK_INT >= 30) {
            asked.setAllowedAuthenticators(BiometricManager.Authenticators.BIOMETRIC_STRONG
                    | BiometricManager.Authenticators.DEVICE_CREDENTIAL);
        } else {
            // Below 30 the button's own listener hears it, and the callback need not.
            asked.setNegativeButton("Cancel", main, (dialog, which) -> answer(ask, SAID_NO, "", null));
        }
        asked.build().authenticate(new BiometricPrompt.CryptoObject(signature), new CancellationSignal(), main,
                new BiometricPrompt.AuthenticationCallback() {
                    @Override
                    public void onAuthenticationSucceeded(BiometricPrompt.AuthenticationResult result) {
                        // No signature back from the prompt means none can be made: a refusal, never a yes.
                        BiometricPrompt.CryptoObject over = result.getCryptoObject();
                        Signature unlocked = over == null ? null : over.getSignature();
                        if (unlocked == null) {
                            answer(ask, NO_SIGNATURE, "", null);
                        } else {
                            sign(ask, unlocked, data);
                        }
                    }

                    @Override
                    public void onAuthenticationError(int code, CharSequence said) {
                        answer(ask, PROMPT_ERROR, String.valueOf(said), null);
                    }
                });
    }

    /**
     * The device credential's own screen, every time. The key's 60 seconds would count from any unlock of the phone, so
     * only this screen's OK signs.
     */
    @SuppressWarnings("deprecation")
    private static void confirm(ComponentActivity activity, long ask, String words, byte[] data) {
        KeyguardManager keyguard = activity.getSystemService(KeyguardManager.class);
        Intent screen = keyguard == null ? null : keyguard.createConfirmDeviceCredentialIntent(TITLE, words);
        if (screen == null) {
            answer(ask, NO_LOCK, "", null);
            return;
        }
        ActivityResultLauncher<?>[] own = new ActivityResultLauncher<?>[1];
        ActivityResultLauncher<Intent> launcher = activity.getActivityResultRegistry().register(
                "neue.remote.confirm." + UUID.randomUUID(), new ActivityResultContracts.StartActivityForResult(), result -> {
                    own[0].unregister();
                    if (result.getResultCode() != Activity.RESULT_OK) {
                        answer(ask, SAID_NO, "", null);
                    } else if (WAITING.contains(ask)) {
                        Signature signature = begun(ask);
                        if (signature != null) {
                            sign(ask, signature, data);
                        }
                    }
                });
        own[0] = launcher;
        launcher.launch(screen);
    }
}
