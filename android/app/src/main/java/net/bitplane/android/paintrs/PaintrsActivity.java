package net.bitplane.android.paintrs;

import android.app.NativeActivity;
import android.content.ClipData;
import android.content.Intent;
import android.database.Cursor;
import android.graphics.Insets;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.ext.SdkExtensions;
import android.provider.MediaStore;
import android.provider.OpenableColumns;
import android.util.Log;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.window.OnBackInvokedDispatcher;
import java.io.File;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;

/**
 * Runs Paintrs full screen. The editor itself is native code; this hides the system bars, tells
 * the native side where the display cutout, any visible bars and the keyboard are, so the UI can
 * keep clear of them, and passes on the back button, shared pictures and the photo picker.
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

    /**
     * The picture chosen in the photo picker is in the {@code picked} folder, to open or paste.
     * If the folder is empty, it couldn't be read.
     */
    private static native void nativePicked(boolean paste);

    private static final int PICK_OPEN = 1;
    private static final int PICK_PASTE = 2;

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

    /** Called from native code: lets the person choose a picture from their photos. */
    public void pickImage(boolean paste) {
        runOnUiThread(() -> {
            Intent pick;
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU
                    || SdkExtensions.getExtensionVersion(Build.VERSION_CODES.R) >= 2) {
                pick = new Intent(MediaStore.ACTION_PICK_IMAGES);
            } else {
                pick = new Intent(Intent.ACTION_OPEN_DOCUMENT)
                        .addCategory(Intent.CATEGORY_OPENABLE)
                        .setType("image/*");
            }
            startActivityForResult(pick, paste ? PICK_PASTE : PICK_OPEN);
        });
    }

    @Override
    @SuppressWarnings("deprecation")
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (request != PICK_OPEN && request != PICK_PASTE) {
            return;
        }
        Uri uri = result == RESULT_OK && data != null ? data.getData() : null;
        if (uri == null) {
            return;
        }
        boolean paste = request == PICK_PASTE;
        // A photo can be large, and might come from the cloud: copy it off the main thread.
        new Thread(() -> {
            File folder = new File(getFilesDir(), "picked");
            File[] old = folder.listFiles();
            if (old != null) {
                for (File file : old) {
                    file.delete();
                }
            }
            folder.mkdirs();
            try (InputStream in = getContentResolver().openInputStream(uri)) {
                if (in == null) {
                    throw new java.io.FileNotFoundException(uri.toString());
                }
                Files.copy(in, new File(folder, name(uri)).toPath(),
                        StandardCopyOption.REPLACE_EXISTING);
            } catch (Exception error) {
                Log.w("Paintrs", "Could not read the picked picture", error);
                File[] partial = folder.listFiles();
                if (partial != null) {
                    for (File file : partial) {
                        file.delete();
                    }
                }
            }
            nativePicked(paste);
        }).start();
    }

    /** The picked picture's name, safe to use as a file name. */
    private String name(Uri uri) {
        String name = null;
        try (Cursor cursor = getContentResolver().query(
                uri, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (cursor != null && cursor.moveToFirst() && !cursor.isNull(0)) {
                name = cursor.getString(0);
            }
        } catch (Exception ignored) {
            // The name is only a label: go without it.
        }
        if (name == null || name.isEmpty()) {
            name = "Photo";
        }
        // The photo picker hides the file's name behind a number, such as 25.jpg.
        int dot = name.lastIndexOf('.');
        String stem = dot < 0 ? name : name.substring(0, dot);
        if (stem.matches("[0-9]+")) {
            name = "Photo" + (dot < 0 ? "" : name.substring(dot));
        }
        name = name.replace('/', '_');
        return name.startsWith(".") ? "_" + name : name;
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
