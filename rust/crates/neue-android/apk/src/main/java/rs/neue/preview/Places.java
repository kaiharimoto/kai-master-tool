package rs.neue.preview;

import android.content.ContentResolver;
import android.content.Context;
import android.database.Cursor;
import android.net.ConnectivityManager;
import android.net.Uri;
import android.os.Bundle;
import android.provider.DocumentsContract;
import android.provider.DocumentsContract.Document;

import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.List;

/**
 * What a thread of Rust's asks of the system and waits for (R7.10b): the documents of a folder the person granted
 * ({@code TreeStore} in the Kotlin app's SyncPlatform.android.kt). Each is one act of the system's and no more: which are
 * done, in which order and what is believed is Rust's (neue-store's tree_place.rs), where it is tested. What goes wrong is
 * thrown, and Rust keeps the exception's name alone: its message may name the person's folder.
 */
final class Places {
    private final ContentResolver resolver;
    private final ConnectivityManager network;

    Places(Context context) {
        resolver = context.getApplicationContext().getContentResolver();
        network = context.getApplicationContext().getSystemService(ConnectivityManager.class);
    }

    /** Whether the network the device is on costs nothing by how much is fetched ({@code onUnmeteredNetwork}). */
    boolean unmetered() {
        return network != null && !network.isActiveNetworkMetered();
    }

    private static Uri at(String tree, String id) {
        return DocumentsContract.buildDocumentUriUsingTree(Uri.parse(tree), id);
    }

    /** The granted folder's own id. */
    String root(String tree) {
        return DocumentsContract.getTreeDocumentId(Uri.parse(tree));
    }

    /** What is in the folder {@code id}: an id, a name and {@code folder} or {@code file}, one after another. */
    String[] children(String tree, String id) throws IOException {
        Uri uri = DocumentsContract.buildChildDocumentsUriUsingTree(Uri.parse(tree), id);
        String[] asked = {Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME, Document.COLUMN_MIME_TYPE};
        List<String> out = new ArrayList<>();
        try (Cursor cursor = resolver.query(uri, asked, null, null, null)) {
            // Kotlin takes no answer for an empty folder, and an empty folder for one no other device is in.
            if (cursor == null) {
                throw new IOException("no answer");
            }
            // A provider still fetching the folder, or one that could not, answers with what it has so far.
            Bundle said = cursor.getExtras();
            if (said != null
                    && (said.getBoolean(DocumentsContract.EXTRA_LOADING) || said.getString(DocumentsContract.EXTRA_ERROR) != null)) {
                throw new IOException("not all of the folder is here yet");
            }
            while (cursor.moveToNext()) {
                String child = cursor.getString(0);
                String name = cursor.getString(1);
                if (child != null && name != null) {
                    out.add(child);
                    out.add(name);
                    out.add(Document.MIME_TYPE_DIR.equals(cursor.getString(2)) ? "folder" : "file");
                }
            }
        }
        return out.toArray(new String[0]);
    }

    /** A folder or an empty file made in {@code parent}: its id, and the name its provider gave it. */
    String[] make(String tree, String parent, String name, boolean folder) throws IOException {
        String type = folder ? Document.MIME_TYPE_DIR : "application/octet-stream";
        return named(DocumentsContract.createDocument(resolver, at(tree, parent), type, name));
    }

    /** The document {@code id} renamed: its id from now on, and its name. */
    String[] rename(String tree, String id, String name) throws IOException {
        return named(DocumentsContract.renameDocument(resolver, at(tree, id), name));
    }

    private String[] named(Uri document) throws IOException {
        if (document == null) {
            throw new IOException("no document");
        }
        try (Cursor cursor = resolver.query(document, new String[] {Document.COLUMN_DISPLAY_NAME}, null, null, null)) {
            if (cursor == null || !cursor.moveToFirst() || cursor.getString(0) == null) {
                throw new IOException("no name");
            }
            return new String[] {DocumentsContract.getDocumentId(document), cursor.getString(0)};
        }
    }

    /** The file {@code id}, whole; null where it is larger than {@code most}, or than this device can hold. */
    byte[] read(String tree, String id, long most) throws IOException {
        try (InputStream in = resolver.openInputStream(at(tree, id))) {
            if (in == null) {
                throw new IOException("no stream");
            }
            return Whole.read(in, most);
        } catch (OutOfMemoryError e) {
            return null;
        }
    }

    /** The file {@code id} made to hold these and nothing else. */
    void write(String tree, String id, byte[] bytes) throws IOException {
        try (OutputStream out = resolver.openOutputStream(at(tree, id), "wt")) {
            if (out == null) {
                throw new IOException("no stream");
            }
            out.write(bytes);
            out.flush();
            if (out instanceof FileOutputStream) {
                try {
                    // On the disk before it is given its name; a provider's pipe has none to be on.
                    ((FileOutputStream) out).getFD().sync();
                } catch (IOException ignored) {
                    // As written as this provider can say.
                }
            }
        }
    }

    /** The document {@code id} taken away. */
    void delete(String tree, String id) throws IOException {
        if (!DocumentsContract.deleteDocument(resolver, at(tree, id))) {
            throw new IOException("not deleted");
        }
    }
}
