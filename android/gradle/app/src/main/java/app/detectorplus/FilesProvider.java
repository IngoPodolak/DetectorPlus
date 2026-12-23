package app.detectorplus;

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
import java.io.IOException;

/**
 * Lets other apps read files the app saved itself, read only and only with
 * the permission granted for one opening: a downloaded app update
 * (files/detector_tool/update/*.apk) for the system installer and downloaded
 * manuals (files/detector_tool/handbuecher/…/*.pdf) for a PDF viewer.
 */
public class FilesProvider extends ContentProvider {
    /** content:// address of a file below files/detector_tool, or null. */
    public static Uri uriFor(Context c, File f) {
        try {
            String base = base(c).getCanonicalPath() + File.separator;
            String path = f.getCanonicalPath();
            if (!path.startsWith(base)) {
                return null;
            }
            Uri.Builder b = new Uri.Builder().scheme("content").authority(c.getPackageName() + ".files");
            for (String part : path.substring(base.length()).split(java.util.regex.Pattern.quote(File.separator))) {
                b.appendPath(part);
            }
            return b.build();
        } catch (IOException e) {
            return null;
        }
    }

    /** Type by file ending (only what the app hands out). */
    public static String typeOf(String name) {
        String n = name.toLowerCase(java.util.Locale.ROOT);
        if (n.endsWith(".apk")) {
            return "application/vnd.android.package-archive";
        }
        if (n.endsWith(".pdf")) {
            return "application/pdf";
        }
        if (n.endsWith(".txt") || n.endsWith(".csv")) {
            return "text/plain";
        }
        return "application/octet-stream";
    }

    private static File base(Context c) {
        return new File(c.getFilesDir(), "detector_tool");
    }

    private File fileFor(Uri uri) throws FileNotFoundException {
        try {
            File base = base(getContext());
            File f = new File(base, uri.getPath() == null ? "" : uri.getPath());
            String b = base.getCanonicalPath() + File.separator;
            String n = f.getName().toLowerCase(java.util.Locale.ROOT);
            boolean allowed = n.endsWith(".apk") || n.endsWith(".pdf") || n.endsWith(".txt") || n.endsWith(".csv");
            if (!f.getCanonicalPath().startsWith(b) || !allowed || !f.isFile()) {
                throw new FileNotFoundException(f.getName());
            }
            return f;
        } catch (IOException e) {
            throw new FileNotFoundException(e.getMessage());
        }
    }

    @Override
    public boolean onCreate() {
        return true;
    }

    @Override
    public String getType(Uri uri) {
        return typeOf(uri.getLastPathSegment() == null ? "" : uri.getLastPathSegment());
    }

    @Override
    public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        return ParcelFileDescriptor.open(fileFor(uri), ParcelFileDescriptor.MODE_READ_ONLY);
    }

    @Override
    public Cursor query(Uri uri, String[] projection, String selection, String[] args, String sort) {
        try {
            File f = fileFor(uri);
            MatrixCursor c = new MatrixCursor(new String[] {OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE});
            c.addRow(new Object[] {f.getName(), f.length()});
            return c;
        } catch (FileNotFoundException e) {
            return null;
        }
    }

    @Override
    public Uri insert(Uri uri, ContentValues values) {
        return null;
    }

    @Override
    public int delete(Uri uri, String selection, String[] args) {
        return 0;
    }

    @Override
    public int update(Uri uri, ContentValues values, String selection, String[] args) {
        return 0;
    }
}
