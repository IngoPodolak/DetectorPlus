package app.detectorplus;

import android.Manifest;
import android.app.NativeActivity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.provider.Settings;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowManager;
import java.io.File;

/**
 * Shell around the native Detector+ app: starts the Bluetooth bridge, asks for
 * the Bluetooth permissions and tells the app how much room the status bar,
 * navigation bar and keyboard take, and whether the phone is in dark mode.
 */
public class MainActivity extends NativeActivity {
    static {
        System.loadLibrary("detector_plus_android");
    }

    private static native void nativeInit();

    private static native void nativeInsets(int top, int bottom, int left, int right);

    private static native void nativeNight(boolean night);

    private static native void nativeLanguage(String tag);

    /** The running activity, for the app update. */
    private static volatile MainActivity current;

    /**
     * App update: hands the downloaded APK (in files/update/) to the system
     * installer. Returns 1 when the installer opened, 0 when installing from
     * this app must first be allowed (the settings page is opened), -1 on error.
     * Called from the native app on a worker thread.
     */
    public static int installApk(String path) {
        final MainActivity a = current;
        if (a == null) {
            return -1;
        }
        try {
            if (Build.VERSION.SDK_INT >= 26 && !a.getPackageManager().canRequestPackageInstalls()) {
                a.runOnUiThread(() -> {
                    Intent s = new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:" + a.getPackageName()));
                    s.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                    a.startActivity(s);
                });
                return 0;
            }
            final Uri uri = FilesProvider.uriFor(a, new File(path));
            if (uri == null) {
                return -1;
            }
            a.runOnUiThread(() -> {
                Intent i = new Intent(Intent.ACTION_VIEW);
                i.setDataAndType(uri, "application/vnd.android.package-archive");
                i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_ACTIVITY_NEW_TASK);
                a.startActivity(i);
            });
            return 1;
        } catch (Exception e) {
            return -1;
        }
    }

    /**
     * Keeps the screen on while a firmware is transferred (a phone going to
     * sleep breaks the Bluetooth transfer off). Called from the native app.
     */
    public static void keepScreenOn(boolean on) {
        final MainActivity a = current;
        if (a == null) {
            return;
        }
        a.runOnUiThread(() -> {
            if (on) {
                a.getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
            } else {
                a.getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
            }
        });
    }

    /**
     * Opens a web page, e-mail or phone link, or a file the app saved (e.g. a
     * downloaded manual PDF) in a fitting app. Called from the native app.
     */
    public static void openUrl(String target) {
        final MainActivity a = current;
        if (a == null || target == null || target.isEmpty()) {
            return;
        }
        a.runOnUiThread(() -> {
            try {
                Intent i = new Intent(Intent.ACTION_VIEW);
                if (target.startsWith("/")) {
                    File f = new File(target);
                    Uri u = f.isFile() ? FilesProvider.uriFor(a, f) : null;
                    if (u == null) {
                        tell(a, "Datei nicht gefunden.", "File not found.");
                        return;
                    }
                    i.setDataAndType(u, FilesProvider.typeOf(f.getName()));
                    i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
                } else {
                    i.setData(Uri.parse(target));
                }
                i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                a.startActivity(i);
            } catch (android.content.ActivityNotFoundException e) {
                tell(a, "Keine App zum Öffnen gefunden (z. B. PDF-Anzeige).", "No app found to open this (e.g. a PDF viewer).");
            } catch (Throwable e) {
                tell(a, "Konnte nicht geöffnet werden.", "Could not be opened.");
            }
        });
    }

    private static void tell(MainActivity a, String de, String en) {
        boolean german = java.util.Locale.getDefault().getLanguage().equals("de");
        android.widget.Toast.makeText(a, german ? de : en, android.widget.Toast.LENGTH_LONG).show();
    }

    /** "Kopieren" in the app: put the text on the Android clipboard. */
    public static void copyText(String text) {
        final MainActivity a = current;
        if (a == null || text == null) {
            return;
        }
        a.runOnUiThread(() -> {
            try {
                ClipboardManager cm = (ClipboardManager) a.getSystemService(Context.CLIPBOARD_SERVICE);
                if (cm != null) {
                    cm.setPrimaryClip(ClipData.newPlainText("Detector+", text));
                }
            } catch (Throwable ignored) {
                // nothing copied, the app keeps running
            }
        });
    }

    /**
     * A Java error that would end the app is noted in files/detector_tool/absturz.txt
     * (shown in the update log at the next start), then handled as before.
     */
    private void noteCrashes() {
        final Thread.UncaughtExceptionHandler before = Thread.getDefaultUncaughtExceptionHandler();
        final File dir = new File(getFilesDir(), "detector_tool");
        Thread.setDefaultUncaughtExceptionHandler((thread, ex) -> {
            try {
                dir.mkdirs();
                java.io.StringWriter sw = new java.io.StringWriter();
                ex.printStackTrace(new java.io.PrintWriter(sw));
                String[] lines = sw.toString().split("\n");
                StringBuilder sb = new StringBuilder();
                sb.append(new java.text.SimpleDateFormat("dd.MM.yyyy HH:mm:ss", java.util.Locale.GERMANY).format(new java.util.Date()));
                sb.append(" Java-Fehler im Ablauf „").append(thread.getName()).append("“:");
                for (int k = 0; k < Math.min(lines.length, 6); k++) {
                    sb.append(' ').append(lines[k].trim());
                }
                sb.append('\n');
                try (java.io.FileWriter w = new java.io.FileWriter(new File(dir, "absturz.txt"), true)) {
                    w.write(sb.toString());
                }
            } catch (Throwable ignored) {
                // noting must never hide the original error
            }
            if (before != null) {
                before.uncaughtException(thread, ex);
            }
        });
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        current = this;
        noteCrashes();
        nativeInit();
        // phone language, for "Sprache: System" (German, otherwise English)
        nativeLanguage(java.util.Locale.getDefault().toLanguageTag());
        super.onCreate(savedInstanceState);
        askPermissions();
        reportNight(getResources().getConfiguration());

        View decor = getWindow().getDecorView();
        decor.setOnApplyWindowInsetsListener((v, insets) -> {
            reportInsets(insets);
            return v.onApplyWindowInsets(insets);
        });
        decor.requestApplyInsets();
    }

    private void reportInsets(WindowInsets insets) {
        if (Build.VERSION.SDK_INT >= 30) {
            android.graphics.Insets i = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
            nativeInsets(i.top, i.bottom, i.left, i.right);
        } else {
            nativeInsets(insets.getSystemWindowInsetTop(), insets.getSystemWindowInsetBottom(), insets.getSystemWindowInsetLeft(), insets.getSystemWindowInsetRight());
        }
    }

    private void askPermissions() {
        String[] wanted;
        if (Build.VERSION.SDK_INT >= 31) {
            wanted = new String[] {Manifest.permission.BLUETOOTH_SCAN, Manifest.permission.BLUETOOTH_CONNECT};
        } else {
            wanted = new String[] {Manifest.permission.ACCESS_FINE_LOCATION};
        }
        boolean missing = false;
        for (String p : wanted) {
            if (checkSelfPermission(p) != PackageManager.PERMISSION_GRANTED) {
                missing = true;
            }
        }
        if (missing) {
            requestPermissions(wanted, 1);
        }
    }

    private void reportNight(Configuration c) {
        nativeNight((c.uiMode & Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES);
    }

    @Override
    public void onConfigurationChanged(Configuration c) {
        super.onConfigurationChanged(c);
        reportNight(c);
        getWindow().getDecorView().requestApplyInsets();
    }
}
