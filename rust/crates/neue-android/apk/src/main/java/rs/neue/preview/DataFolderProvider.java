package rs.neue.preview;

import android.content.Context;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.os.CancellationSignal;
import android.os.ParcelFileDescriptor;
import android.provider.DocumentsContract.Document;
import android.provider.DocumentsContract.Root;
import android.provider.DocumentsProvider;
import android.webkit.MimeTypeMap;
import java.io.FileNotFoundException;
import java.util.Locale;

/**
 * The app's data folder lent to the system's Files app, read only, as Kotlin's {@code DataFolderProvider}: Android keeps an app's
 * folder from every other app. Only the system's document picker and Files app may ask ({@code MANAGE_DOCUMENTS} in the
 * manifest), and nothing here writes, renames or deletes. What is lent and what never is, the keys first of all, is Rust's to
 * say ({@code neue_host::lent}): no path is made, looked at or opened here.
 */
public final class DataFolderProvider extends DocumentsProvider {
    /** {@code DataTree.ROOT}. */
    private static final String ROOT = "data";

    private static final String[] ROOT_COLUMNS = {
        Root.COLUMN_ROOT_ID, Root.COLUMN_DOCUMENT_ID, Root.COLUMN_TITLE, Root.COLUMN_SUMMARY, Root.COLUMN_FLAGS,
        Root.COLUMN_ICON, Root.COLUMN_AVAILABLE_BYTES,
    };

    private static final String[] DOCUMENT_COLUMNS = {
        Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME, Document.COLUMN_MIME_TYPE, Document.COLUMN_SIZE,
        Document.COLUMN_LAST_MODIFIED, Document.COLUMN_FLAGS,
    };

    /** The library, which the app may not have loaded: the system asks whether or not it is open. */
    private static final class Library {
        static final boolean HERE = load();

        private static boolean load() {
            try {
                System.loadLibrary("neue_android");
                Rust.loadedNow();
                return true;
            } catch (UnsatisfiedLinkError e) {
                return false;
            }
        }
    }

    @Override
    public boolean onCreate() {
        return true;
    }

    private String files() {
        Context context = getContext();
        return context == null ? "" : context.getFilesDir().getPath();
    }

    /** The app's name, as the launcher has it. */
    private String title() {
        Context context = getContext();
        return context == null ? "" : context.getApplicationInfo().loadLabel(context.getPackageManager()).toString();
    }

    private String[] lines(String id, boolean inside) throws FileNotFoundException {
        String said = Library.HERE ? Rust.lent(files(), id, inside) : null;
        if (said == null) {
            throw new FileNotFoundException(id);
        }
        return said.isEmpty() ? new String[0] : said.split("\n");
    }

    @Override
    public Cursor queryRoots(String[] projection) {
        MatrixCursor cursor = new MatrixCursor(projection != null ? projection : ROOT_COLUMNS);
        try {
            lines(ROOT, false);
        } catch (FileNotFoundException e) {
            // An app never opened has no folder to lend.
            return cursor;
        }
        Context context = getContext();
        cursor.newRow()
                .add(Root.COLUMN_ROOT_ID, ROOT)
                .add(Root.COLUMN_DOCUMENT_ID, ROOT)
                .add(Root.COLUMN_TITLE, title())
                .add(Root.COLUMN_SUMMARY, "The app's data, read only")
                .add(Root.COLUMN_FLAGS, Root.FLAG_LOCAL_ONLY | Root.FLAG_SUPPORTS_IS_CHILD)
                .add(Root.COLUMN_ICON, icon(context))
                .add(Root.COLUMN_AVAILABLE_BYTES, context == null ? null : context.getFilesDir().getFreeSpace());
        return cursor;
    }

    /** The app's own icon where it has one, else the system's for an app. */
    private static int icon(Context context) {
        int own = context == null ? 0 : context.getApplicationInfo().icon;
        return own != 0 ? own : android.R.mipmap.sym_def_app_icon;
    }

    @Override
    public Cursor queryDocument(String documentId, String[] projection) throws FileNotFoundException {
        return rows(lines(documentId, false), projection);
    }

    @Override
    public Cursor queryChildDocuments(String parentDocumentId, String[] projection, String sortOrder)
            throws FileNotFoundException {
        return rows(lines(parentDocumentId, true), projection);
    }

    @Override
    public ParcelFileDescriptor openDocument(String documentId, String mode, CancellationSignal signal)
            throws FileNotFoundException {
        int file = Library.HERE ? Rust.lentOpen(files(), documentId, mode) : -1;
        if (file < 0) {
            throw new FileNotFoundException(documentId);
        }
        return ParcelFileDescriptor.adoptFd(file);
    }

    @Override
    public boolean isChildDocument(String parentDocumentId, String documentId) {
        return Library.HERE && Rust.lentUnder(parentDocumentId, documentId);
    }

    private Cursor rows(String[] lines, String[] projection) {
        MatrixCursor cursor = new MatrixCursor(projection != null ? projection : DOCUMENT_COLUMNS);
        for (String line : lines) {
            String[] parts = line.split(" ", 4);
            boolean folder = "folder".equals(parts[0]);
            String id = parts[3];
            String name = id.equals(ROOT) ? title() : id.substring(id.lastIndexOf('/') + 1);
            cursor.newRow()
                    .add(Document.COLUMN_DOCUMENT_ID, id)
                    .add(Document.COLUMN_DISPLAY_NAME, name)
                    .add(Document.COLUMN_MIME_TYPE, folder ? Document.MIME_TYPE_DIR : type(name))
                    .add(Document.COLUMN_SIZE, folder ? null : Long.valueOf(parts[1]))
                    .add(Document.COLUMN_LAST_MODIFIED, Long.valueOf(parts[2]))
                    .add(Document.COLUMN_FLAGS, 0);
        }
        return cursor;
    }

    /** What kind of file it is; the app's own, which the system does not know, are read as text. */
    private static String type(String name) {
        String ending = name.substring(name.lastIndexOf('.') + 1).toLowerCase(Locale.ROOT);
        String known = MimeTypeMap.getSingleton().getMimeTypeFromExtension(ending);
        if (known != null) {
            return known;
        }
        switch (ending) {
            case "md":
                return "text/markdown";
            case "jsonl":
            case "ydk":
            case "ydkx":
            case "ydkw":
            case "log":
                return "text/plain";
            default:
                return "application/octet-stream";
        }
    }
}
