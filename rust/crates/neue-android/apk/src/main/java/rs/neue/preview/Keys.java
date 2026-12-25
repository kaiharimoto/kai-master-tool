package rs.neue.preview;

import android.os.Build;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import java.security.GeneralSecurityException;
import java.security.KeyStore;
import java.util.Arrays;
import javax.crypto.AEADBadTagException;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

/**
 * The person's keys on a phone or a tablet, shut with AES-GCM under a key that lives in the Android Keystore and never
 * leaves it ({@code SecretStore} in {@code AiPlatform.android.kt}): the file alone, copied off the device, is noise. The
 * file itself is Rust's ({@code neue-store}'s {@code secrets.rs}); it is laid out as Kotlin lays it out, the twelve bytes
 * each shutting begins with and then what was shut, under the same name in the Keystore.
 *
 * <p>Nothing says why the Keystore would not: whoever asks is given {@code null}, and no line of any log holds a word of it.
 */
final class Keys {
    private static final String STORE = "AndroidKeyStore";
    private static final String ALIAS = "neue-ai-secrets";
    /** A key made to learn whether the Keystore answers, and let go of at once. */
    private static final String TRIAL = "neue-ai-trial";
    private static final String CIPHER = "AES/GCM/NoPadding";
    private static final int IV_BYTES = 12;
    private static final int TAG_BITS = 128;

    private Keys() {}

    /** The bytes to keep for {@code plain}; {@code null} when the Keystore would not. */
    static synchronized byte[] shut(byte[] plain) {
        try {
            SecretKey key = kept();
            Cipher cipher = Cipher.getInstance(CIPHER);
            cipher.init(Cipher.ENCRYPT_MODE, key == null ? made(ALIAS) : key);
            byte[] iv = cipher.getIV();
            byte[] shut = cipher.doFinal(plain);
            if (iv == null || iv.length != IV_BYTES) return null;
            byte[] all = Arrays.copyOf(iv, IV_BYTES + shut.length);
            System.arraycopy(shut, 0, all, IV_BYTES, shut.length);
            return all;
        } catch (Exception refused) {
            return null;
        }
    }

    /**
     * What was shut in {@code kept}; {@code null} when it was not shut here or the Keystore would not. No key is made for it:
     * one made now opens nothing that was shut before it.
     */
    static synchronized byte[] open(byte[] kept) {
        try {
            SecretKey key = kept();
            if (key == null || kept.length < IV_BYTES) return null;
            Cipher cipher = Cipher.getInstance(CIPHER);
            cipher.init(Cipher.DECRYPT_MODE, key, new GCMParameterSpec(TAG_BITS, kept, 0, IV_BYTES));
            return cipher.doFinal(kept, IV_BYTES, kept.length - IV_BYTES);
        } catch (Exception refused) {
            return null;
        }
    }

    /**
     * Whether the Keystore answered and can never open {@code shut}: it holds no key of the app's (a file brought to another
     * device, or the app's keys cleared), or the bytes are not what was shut with the one it holds. A Keystore that would not
     * answer has lost nothing.
     */
    static synchronized boolean lost(byte[] shut) {
        try {
            SecretKey key = kept();
            if (key == null || shut.length < IV_BYTES + TAG_BITS / 8) return true;
            Cipher cipher = Cipher.getInstance(CIPHER);
            cipher.init(Cipher.DECRYPT_MODE, key, new GCMParameterSpec(TAG_BITS, shut, 0, IV_BYTES));
            cipher.doFinal(shut, IV_BYTES, shut.length - IV_BYTES);
            return false;
        } catch (AEADBadTagException another) {
            return true;
        } catch (Exception refused) {
            return false;
        }
    }

    /**
     * The app's key; {@code null} only where the Keystore answered that it holds none. Asked by {@code getKey} and never by
     * {@code getEntry}, which gives {@code null} for a Keystore that is only busy too (AOSP's {@code AndroidKeyStoreSpi}): taken
     * for a key that is gone, a new one would be made over the good one, and every key shut with it be lost.
     *
     * <p>Until Android 12 {@code getKey} gives {@code null} for one that is away as well. There it is believed only once the
     * Keystore has made another key and still has none of the app's: one that is away makes none, and that throws.
     */
    private static SecretKey kept() throws Exception {
        KeyStore store = KeyStore.getInstance(STORE);
        store.load(null);
        // Something else under the name is no key that is gone: the cast throws, and nothing is made in its place.
        SecretKey key = (SecretKey) store.getKey(ALIAS, null);
        if (key != null || Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) return key;
        made(TRIAL);
        store.deleteEntry(TRIAL);
        return (SecretKey) store.getKey(ALIAS, null);
    }

    private static SecretKey made(String alias) throws GeneralSecurityException {
        KeyGenerator generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, STORE);
        generator.init(
                new KeyGenParameterSpec.Builder(
                                alias, KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                        .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                        .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                        .setKeySize(256)
                        .build());
        return generator.generateKey();
    }
}
