// SPDX-License-Identifier: GPL-3.0-or-later
package gg.warpzone.wusel_engine;

import android.app.Activity;
import android.content.ClipData;
import android.content.ContentResolver;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.provider.OpenableColumns;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.List;

/**
 * Maps, packs and whatever else the player hands over: chosen in the system's window, opened
 * with the game or shared with it. Other apps give us no files but something to read from, for
 * as long as the activity lives, so we make copies (files/handed). What is in them, the native
 * side finds out; it asks with take() and deletes the copies.
 */
final class HandedFiles {
    /** More at once are a mistake (somebody chose all photos). */
    private static final int MOST = 200;

    /** Copies that are ready, a path in each line; null: nothing new. */
    private String ready;
    /** Every copy has a folder of its own: two apps may give us the same name. */
    private int number;

    /** Whether another app hands us something with this intent. */
    static boolean in(Intent intent) {
        String action = intent == null ? null : intent.getAction();
        // (from the list of recent apps the same intent comes again)
        return (Intent.ACTION_VIEW.equals(action) || Intent.ACTION_SEND.equals(action) || Intent.ACTION_SEND_MULTIPLE.equals(action))
            && (intent.getFlags() & Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) == 0;
    }

    /** What an intent, or the answer of the system's window, is about. */
    @SuppressWarnings("deprecation")
    private static List<Uri> all(Intent intent) {
        ArrayList<Uri> all = new ArrayList<>();
        ClipData clip = intent.getClipData();
        if (clip != null) {
            for (int i = 0; i < clip.getItemCount(); i++) add(all, clip.getItemAt(i).getUri());
        }
        add(all, intent.getData());
        try {
            if (Intent.ACTION_SEND.equals(intent.getAction())) add(all, (Uri) intent.getParcelableExtra(Intent.EXTRA_STREAM));
            if (Intent.ACTION_SEND_MULTIPLE.equals(intent.getAction())) {
                ArrayList<Uri> more = intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM);
                if (more != null) for (Uri u : more) add(all, u);
            }
        } catch (RuntimeException e) {
            // (another app may put anything there)
        }
        return all;
    }

    /** Only what other apps offer to read, never a path: that could be a file of our own. */
    private static void add(List<Uri> all, Uri uri) {
        if (uri != null && ContentResolver.SCHEME_CONTENT.equals(uri.getScheme()) && !all.contains(uri) && all.size() < MOST) all.add(uri);
    }

    private static File folder(Activity activity) {
        return new File(activity.getFilesDir(), "handed");
    }

    /** At start: copies that a game which was closed left behind. */
    static void clean(Activity activity) {
        File[] old = folder(activity).listFiles();
        if (old == null) return;
        for (File f : old) {
            File[] in = f.listFiles();
            if (in != null) for (File g : in) g.delete();
            f.delete();
        }
    }

    /** Copy all of it on a thread of its own; `answer`: somebody waits, tell them also if it is nothing. */
    void take(Activity activity, Intent intent, boolean answer) {
        List<Uri> all = intent == null ? new ArrayList<>() : all(intent);
        if (all.isEmpty()) {
            if (answer) add("");
            return;
        }
        ContentResolver from = activity.getContentResolver();
        File folder = folder(activity);
        new Thread(() -> {
            StringBuilder paths = new StringBuilder();
            for (Uri uri : all) paths.append(copy(from, uri, folder)).append('\n');
            add(paths.toString());
        }, "handed").start();
    }

    private synchronized void add(String paths) {
        ready = ready == null ? paths : ready + paths;
    }

    /** The copies since the last call, a path in each line; null: none, or not ready. */
    synchronized String take() {
        String r = ready;
        ready = null;
        return r;
    }

    private synchronized File place(File folder) {
        File f;
        do f = new File(folder, Integer.toString(++number)); while (f.exists());
        f.mkdirs();
        return f;
    }

    /** The path of the copy. If it cannot be read there is no file, and the native side says so. */
    private String copy(ContentResolver from, Uri uri, File folder) {
        File to = new File(place(folder), name(from, uri));
        try (InputStream in = from.openInputStream(uri); OutputStream out = new FileOutputStream(to)) {
            byte[] part = new byte[1 << 16];
            for (int n; (n = in.read(part)) >= 0; ) out.write(part, 0, n);
        } catch (Exception e) {
            // (another app's code runs there: anything can come)
            android.util.Log.w("wusel-engine", "handed over: " + e);
            to.delete();
        }
        return to.getPath();
    }

    /** The file's name, without anything that could lead out of the folder. */
    private static String name(ContentResolver from, Uri uri) {
        String name = null;
        try (Cursor c = from.query(uri, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (c != null && c.moveToFirst()) name = c.getString(0);
        } catch (Exception e) {
            // the address has a name as well
        }
        if (name == null || name.isEmpty()) name = uri.getLastPathSegment();
        return clean(name);
    }

    static String clean(String name) {
        name = name == null ? "" : name.substring(name.lastIndexOf('/') + 1);
        name = name.replaceAll("[\\p{Cntrl}\\\\:*?\"<>|]", "_").replaceAll("^\\.+", "").trim();
        // (the end stays: it says what kind of file it is)
        if (name.length() > 80) name = name.substring(name.length() - 80);
        return name.isEmpty() ? "file" : name;
    }
}
