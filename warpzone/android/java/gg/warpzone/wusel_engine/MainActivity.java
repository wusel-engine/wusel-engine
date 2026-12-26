// SPDX-License-Identifier: GPL-3.0-or-later
package gg.warpzone.wusel_engine;

import android.Manifest;
import android.app.NativeActivity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.provider.Settings;
import android.system.ErrnoException;
import android.system.Os;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;

/**
 * The game's activity: a NativeActivity (the game is libwusel_engine_wz.so) that also
 * keeps the Warpzone launcher's new intent. The activity is singleTask, so a
 * start from the launcher while the game runs arrives in onNewIntent; the
 * native side polls takeNewIntent() and, when the intent asks for it (another
 * player, a room, warp mode), calls restartWithIntent().
 */
public class MainActivity extends NativeActivity {
    /** What we ask other activities for. */
    private static final int FOLDER = 1, FILES = 2, CHOSEN = 3;

    private volatile boolean newIntent;
    /** The address of the folder the player chose; empty: none; null: no answer yet. */
    private volatile String folder;
    /** Files the player chose in the system's window, and those that came from other apps. */
    private final HandedFiles chosen = new HandedFiles(), handed = new HandedFiles();
    /** The window for files is open for somebody who waits (else the system had ended us meanwhile). */
    private volatile boolean waits;
    /** The system's keyboard on the screen. */
    private final Keyboard keyboard = new Keyboard(this);

    @Override
    protected void onCreate(Bundle state) {
        // the launcher's start as environment, before libwusel_engine_wz.so loads
        // (integration.md, Android): always set, a process keeps its
        // environment and a plain Play must not inherit a Vanilla start's
        Intent intent = getIntent();
        String[] args = intent.getStringArrayExtra("warpzone.args");
        setenv("WARPZONE_ARGS", args != null ? String.join("\n", args) : "");
        setenv("WARPZONE_VANILLA", vanilla(intent) ? "1" : "0");
        setenv("WARPZONE_GAMES", intent.getStringExtra("warpzone.games"));
        super.onCreate(state);
        if (Build.VERSION.SDK_INT >= 28) {
            // draw under a camera cutout too
            getWindow().getAttributes().layoutInDisplayCutoutMode =
                WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
        }
        immersive();
        HandedFiles.clean(this);
        if (state == null) hand(getIntent());
    }

    /** Another app opens a file with us, or shares it: no start by the player's own icon. */
    private boolean hand(Intent intent) {
        if (!HandedFiles.in(intent)) return false;
        handed.take(this, intent, false);
        // (a later start with the current intent must not take them again)
        if (intent == getIntent()) setIntent(new Intent(Intent.ACTION_MAIN).setClass(this, MainActivity.class));
        return true;
    }

    /**
     * The system makes the activity anew, for example with other colours for all apps. The game
     * runs once in a process and does not end with its activity: the system would wait for it and
     * then close the app as "not responding". So end here and start again (the system would only
     * close the app); a match was saved when its window went.
     */
    @Override
    protected void onDestroy() {
        if (isChangingConfigurations()) {
            restartWithIntent();
            // (Restarter ends this process before that)
            android.os.SystemClock.sleep(3000);
        }
        if (!isFinishing()) android.os.Process.killProcess(android.os.Process.myPid());
        super.onDestroy();
    }

    @Override
    public void onWindowFocusChanged(boolean focus) {
        super.onWindowFocusChanged(focus);
        if (focus) immersive();
        keyboard.focused(focus);
    }

    @Override
    public void onConfigurationChanged(Configuration now) {
        super.onConfigurationChanged(now);
        keyboard.turned();
    }

    /** Somebody writes in a field with this text, of at most so many letters; `kind` as in Keyboard. */
    public void showKeyboard(String text, int turn, int most, int kind) {
        keyboard.show(text, turn, most, kind);
    }

    /** The field has this text now, whatever was written. */
    public void correctKeyboard(String text, int turn, int seen) {
        keyboard.correct(text, turn, seen);
    }

    public void hideKeyboard() {
        keyboard.hide();
    }

    /** What was written, and how things are with the keyboard; null: as before. */
    public String takeTyped() {
        return keyboard.take();
    }

    /** Full screen: no status bar, navigation bar or taskbar (a swipe shows them for a moment). */
    @SuppressWarnings("deprecation")
    private void immersive() {
        View decor = getWindow().getDecorView();
        if (Build.VERSION.SDK_INT >= 30) {
            getWindow().setDecorFitsSystemWindows(false);
            WindowInsetsController c = decor.getWindowInsetsController();
            if (c != null) {
                c.hide(WindowInsets.Type.systemBars());
                c.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            }
        } else {
            decor.setSystemUiVisibility(View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_FULLSCREEN
                | View.SYSTEM_UI_FLAG_LAYOUT_STABLE | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN);
        }
    }

    private static void setenv(String name, String value) {
        try {
            if (value != null) Os.setenv(name, value, true);
        } catch (ErrnoException ignored) {
        }
    }

    /** Started with the launcher's Vanilla button (`warpzone.vanilla`, launcher 0.3.60+). */
    private static boolean vanilla(Intent intent) {
        if (intent.getBooleanExtra("warpzone.vanilla", false)) return true;
        String[] args = intent.getStringArrayExtra("warpzone.args");
        if (args != null) for (String a : args) if (a.equals("--warpzone-vanilla")) return true;
        return false;
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        boolean was = vanilla(getIntent());
        setIntent(intent);
        boolean fromLauncher = intent.hasExtra("warpzone.vanilla") || intent.hasExtra("warpzone.launched")
            || intent.hasExtra("warpzone.args");
        if (fromLauncher && vanilla(intent) != was) {
            // vanilla mode is read once per process: Vanilla and back start anew
            startActivity(new Intent(intent).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TASK));
            finish();
            Runtime.getRuntime().exit(0);
            return;
        }
        newIntent = true;
    }

    /** Whether a new intent arrived since the last call (getIntent() is it). */
    public boolean takeNewIntent() {
        boolean b = newIntent;
        newIntent = false;
        return b;
    }

    /**
     * Start again with the current intent in a fresh process: the native
     * event loop cannot be made twice in one process. Restarter (its own
     * process) ends this one and starts the activity anew.
     */
    public void restartWithIntent() {
        Intent next = new Intent(getIntent());
        next.setClass(this, MainActivity.class);
        next.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TASK);
        Intent r = new Intent(this, Restarter.class);
        r.putExtra("next", next);
        r.putExtra("pid", android.os.Process.myPid());
        r.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        startActivity(r);
    }

    /** Show the system's window for folders (takeFolder() has the answer); false if there is none. */
    @SuppressWarnings("deprecation")
    public boolean chooseFolder() {
        folder = null;
        try {
            startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE), FOLDER);
            return true;
        } catch (ActivityNotFoundException | SecurityException e) {
            return false;
        }
    }

    @Override
    @SuppressWarnings("deprecation")
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (request == CHOSEN) {
            (waits ? chosen : handed).take(this, result == RESULT_OK ? data : null, waits);
            waits = false;
        }
        if (request != FOLDER) return;
        Uri tree = result == RESULT_OK && data != null ? data.getData() : null;
        folder = tree != null ? tree.toString() : "";
    }

    /** Show the system's window for files (takeFiles() has the answer); false if there is none. */
    @SuppressWarnings("deprecation")
    public boolean chooseFiles() {
        chosen.take();
        // (nobody but us knows what a .map or .s2m is: show all)
        Intent ask = new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*")
            .putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
        waits = true;
        try {
            startActivityForResult(ask, CHOSEN);
            return true;
        } catch (ActivityNotFoundException | SecurityException e) {
            waits = false;
            return false;
        }
    }

    /** What chooseFiles() came to, once: paths of copies, one in each line; empty: none chosen. */
    public String takeFiles() {
        return chosen.take();
    }

    /** The same for files from other apps. */
    public String takeHanded() {
        return handed.take();
    }

    /** What chooseFolder() came to, once. */
    public String takeFolder() {
        String f = folder;
        if (f != null) folder = null;
        return f;
    }

    /** Whether we may read the player's files (the games are among them). */
    public boolean seesFiles() {
        if (Build.VERSION.SDK_INT >= 30) return Environment.isExternalStorageManager();
        return checkSelfPermission(Manifest.permission.READ_EXTERNAL_STORAGE) == PackageManager.PERMISSION_GRANTED;
    }

    /** Ask the player for that: a page of the settings, or a question on older systems. */
    public void askForFiles() {
        runOnUiThread(() -> {
            if (Build.VERSION.SDK_INT < 30) {
                requestPermissions(new String[] {Manifest.permission.READ_EXTERNAL_STORAGE}, FILES);
                return;
            }
            Uri app = Uri.parse("package:" + getPackageName());
            // some devices have only the list of all apps, or not even that
            Intent[] pages = {
                new Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, app),
                new Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION),
                new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, app),
            };
            for (Intent page : pages) {
                try {
                    startActivity(page);
                    return;
                } catch (ActivityNotFoundException | SecurityException e) {
                    // the next one
                }
            }
        });
    }
}
