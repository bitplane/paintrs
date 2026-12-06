package net.bitplane.android.paintrs;

import android.app.NativeActivity;
import android.content.ClipData;
import android.content.Intent;
import android.graphics.Insets;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.window.OnBackInvokedDispatcher;
import java.io.File;

/**
 * Runs Paintrs full screen. The editor itself is native code; this hides the system bars, tells
 * the native side where the display cutout, any visible bars and the keyboard are, so the UI can
 * keep clear of them, and passes on the back button and shared pictures.
 */
public class PaintrsActivity extends NativeActivity {
    static {
        // NativeActivity opens the library itself, but only System.loadLibrary lets Java find
        // nativeInsets in it.
        System.loadLibrary("paintrs");
    }

    private static native void nativeInsets(
            int left, int top, int right, int bottom, int keyboard);

    /** Closes the open menu, dialog or unfinished drawing; false when nothing was open. */
    private static native boolean nativeBack();

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        View decor = getWindow().getDecorView();
        decor.setOnApplyWindowInsetsListener((view, insets) -> {
            Insets clear = insets.getInsets(
                    WindowInsets.Type.displayCutout() | WindowInsets.Type.systemBars());
            Insets keyboard = insets.getInsets(WindowInsets.Type.ime());
            nativeInsets(clear.left, clear.top, clear.right, clear.bottom, keyboard.bottom);
            return view.onApplyWindowInsets(insets);
        });
        hideBars();
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                    OnBackInvokedDispatcher.PRIORITY_DEFAULT, this::back);
        }
    }

    /** Before Android 13 the back button arrives here instead. */
    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        back();
    }

    /**
     * Back closes what is open in the editor, as Escape does. With nothing open the app only goes
     * to the background, as Home would: finishing it would throw the picture away.
     */
    private void back() {
        if (!nativeBack()) {
            moveTaskToBack(true);
        }
    }

    /**
     * Called from native code: offers the picture at {@code path}, a PNG in the folder
     * {@link ShareProvider} serves, to other apps.
     */
    public void share(String path) {
        runOnUiThread(() -> {
            File file = new File(path);
            Uri uri = ShareProvider.uri(this, file);
            Intent send = new Intent(Intent.ACTION_SEND)
                    .setType("image/png")
                    .putExtra(Intent.EXTRA_STREAM, uri)
                    .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            // The chooser previews the picture, and passes on the permission to read it, from
            // the clip.
            send.setClipData(ClipData.newRawUri(file.getName(), uri));
            startActivity(Intent.createChooser(send, null));
        });
    }

    @Override
    public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (focused) {
            hideBars();
        }
    }

    private void hideBars() {
        WindowInsetsController controller = getWindow().getInsetsController();
        if (controller != null) {
            controller.setSystemBarsBehavior(
                    WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            controller.hide(WindowInsets.Type.systemBars());
        }
    }
}
