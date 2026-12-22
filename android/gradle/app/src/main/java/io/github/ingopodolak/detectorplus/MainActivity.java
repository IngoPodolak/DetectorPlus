package io.github.ingopodolak.detectorplus;

import android.Manifest;
import android.app.NativeActivity;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.os.Build;
import android.os.Bundle;
import android.view.View;
import android.view.WindowInsets;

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

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        nativeInit();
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
