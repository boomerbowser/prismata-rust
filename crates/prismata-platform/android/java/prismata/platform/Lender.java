package prismata.platform;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Context;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import java.io.File;
import java.io.FileNotFoundException;
import java.security.SecureRandom;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;

/**
 * Lends the application's own files to the one it shares them with. Android
 * lets no application read another's file by its path.
 *
 * Only what was lent can be asked for, by a number nobody can guess, for as
 * long as this process lives. It is not exported: the leave to read comes with
 * the share, for that file alone.
 */
public final class Lender extends ContentProvider {
    private static final Map<String, File> LENT = new ConcurrentHashMap<>();

    static Uri address(Context context, File file) {
        String key = new java.math.BigInteger(128, new SecureRandom()).toString(16);
        LENT.put(key, file);
        return new Uri.Builder().scheme("content").authority(context.getPackageName() + ".prismata.lender").appendPath(key).build();
    }

    private static File lent(Uri address) { return LENT.get(String.valueOf(address.getLastPathSegment())); }

    @Override public boolean onCreate() { return true; }

    @Override public String getType(Uri address) {
        File file = lent(address);
        return file == null ? null : Panels.kind(file.getName());
    }

    @Override public ParcelFileDescriptor openFile(Uri address, String mode) throws FileNotFoundException {
        File file = lent(address);
        if (file == null) throw new FileNotFoundException();
        return ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY);
    }

    @Override public Cursor query(Uri address, String[] columns, String where, String[] values, String order) {
        File file = lent(address);
        String[] asked = columns == null ? new String[] {OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE} : columns;
        MatrixCursor rows = new MatrixCursor(asked);
        if (file != null) {
            Object[] row = new Object[asked.length];
            for (int i = 0; i < asked.length; i++) {
                if (asked[i].equals(OpenableColumns.DISPLAY_NAME)) row[i] = file.getName();
                else if (asked[i].equals(OpenableColumns.SIZE)) row[i] = file.length();
            }
            rows.addRow(row);
        }
        return rows;
    }

    @Override public Uri insert(Uri address, ContentValues values) { throw new UnsupportedOperationException(); }
    @Override public int delete(Uri address, String where, String[] values) { throw new UnsupportedOperationException(); }
    @Override public int update(Uri address, ContentValues values, String where, String[] of) { throw new UnsupportedOperationException(); }
}
