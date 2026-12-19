package com.wanderdelve.game;

import android.app.NativeActivity;
import android.content.ClipData;
import android.content.ContentValues;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.provider.MediaStore;
import android.provider.OpenableColumns;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.LinkedBlockingQueue;

/**
 * The OS's native activity, which loads the app's library, with what only an activity is told:
 * which files were picked, and giving files to other apps. The app calls it from the library (src/files.rs).
 */
public class GameActivity extends NativeActivity {
    private static final int PICK = 1;

    /** What each picker that closed gave. */
    private final LinkedBlockingQueue<List<Uri>> picked = new LinkedBlockingQueue<>();

    /**
     * Shows the OS's file picker and waits till it closes, so never on the interface's thread.
     * What's picked is copied into the app's cache, in place of the last, since the app can't open
     * it where it is: the copies' paths, a line each.
     */
    public String pick(boolean many) throws IOException, InterruptedException {
        picked.clear();
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        // Not just zips: where a file came from may have it down as anything.
        intent.setType("*/*");
        intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, many);
        startActivityForResult(intent, PICK);
        List<Uri> found = picked.take();

        File folder = new File(getCacheDir(), "picked");
        File[] last = folder.listFiles();
        if (last != null) {
            for (File file : last) {
                file.delete();
            }
        }
        folder.mkdirs();
        StringBuilder paths = new StringBuilder();
        for (Uri uri : found) {
            String otherwise = "picked-" + paths.length() + ".zip";
            File copy = new File(folder, nameOf(uri, otherwise));
            if (copy.exists()) {
                copy = new File(folder, otherwise);
            }
            try (InputStream in = getContentResolver().openInputStream(uri);
                    OutputStream out = new FileOutputStream(copy)) {
                if (in == null) {
                    throw new IOException("the file can't be opened");
                }
                in.transferTo(out);
            }
            paths.append(copy.getPath()).append('\n');
        }
        return paths.toString();
    }

    /**
     * Copies the zip at `path` into the phone's Downloads, where it's kept, and opens the share
     * sheet with it. It copies a piece at a time, since a Game's export can be bigger than the
     * memory there is. Never on the interface's thread.
     */
    public void give(String path) throws IOException {
        File file = new File(path);
        ContentValues values = new ContentValues();
        values.put(MediaStore.MediaColumns.DISPLAY_NAME, file.getName());
        values.put(MediaStore.MediaColumns.MIME_TYPE, "application/zip");
        // Out of other apps' sight till it's whole.
        values.put(MediaStore.MediaColumns.IS_PENDING, 1);
        Uri saved =
                getContentResolver().insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values);
        if (saved == null) {
            throw new IOException("Downloads didn't take the file");
        }
        try (InputStream in = new FileInputStream(file);
                OutputStream out = getContentResolver().openOutputStream(saved)) {
            if (out == null) {
                throw new IOException("Downloads didn't open the file");
            }
            in.transferTo(out);
        } catch (IOException e) {
            getContentResolver().delete(saved, null, null);
            throw e;
        }
        values.clear();
        values.put(MediaStore.MediaColumns.IS_PENDING, 0);
        getContentResolver().update(saved, values, null, null);

        Intent send = new Intent(Intent.ACTION_SEND);
        send.setType("application/zip");
        send.putExtra(Intent.EXTRA_STREAM, saved);
        send.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        startActivity(Intent.createChooser(send, null));
    }

    /** A picked file's name, with nothing in it that could lead out of a folder. */
    private String nameOf(Uri uri, String otherwise) {
        String[] column = {OpenableColumns.DISPLAY_NAME};
        try (Cursor cursor = getContentResolver().query(uri, column, null, null, null)) {
            if (cursor != null && cursor.moveToFirst() && cursor.getString(0) != null) {
                String name = cursor.getString(0).replaceAll("[^A-Za-z0-9._ ()-]", "_");
                if (!name.startsWith(".") && !name.isEmpty()) {
                    return name;
                }
            }
        }
        return otherwise;
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (request != PICK) {
            return;
        }
        List<Uri> found = new ArrayList<>();
        if (result == RESULT_OK && data != null) {
            ClipData several = data.getClipData();
            if (several != null) {
                for (int i = 0; i < several.getItemCount(); i++) {
                    found.add(several.getItemAt(i).getUri());
                }
            } else if (data.getData() != null) {
                found.add(data.getData());
            }
        }
        picked.add(found);
    }
}
