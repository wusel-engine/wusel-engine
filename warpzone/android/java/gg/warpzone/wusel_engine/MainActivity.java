// SPDX-License-Identifier: GPL-3.0-or-later
package gg.warpzone.wusel_engine;

import android.app.NativeActivity;
import android.content.Intent;
import android.os.Build;
import android.os.Bundle;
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
    private volatile boolean newIntent;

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
    }

    @Override
    public void onWindowFocusChanged(boolean focus) {
        super.onWindowFocusChanged(focus);
        if (focus) immersive();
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
}
