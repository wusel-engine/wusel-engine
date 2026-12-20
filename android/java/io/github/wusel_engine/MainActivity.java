// SPDX-License-Identifier: GPL-3.0-or-later
package io.github.wusel_engine;

import android.app.NativeActivity;
import android.content.Intent;
import android.os.Build;
import android.os.Bundle;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;

/**
 * The game's activity: a NativeActivity (the game is libwusel_engine.so),
 * full screen. The activity is singleTask, so a new start while the game
 * runs arrives in onNewIntent; the native side polls takeNewIntent() and
 * may call restartWithIntent() to start again with it.
 */
public class MainActivity extends NativeActivity {
    private volatile boolean newIntent;

    @Override
    protected void onCreate(Bundle state) {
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

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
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
        next.setClass(this, getClass());
        next.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TASK);
        Intent r = new Intent(this, Restarter.class);
        r.putExtra("next", next);
        r.putExtra("pid", android.os.Process.myPid());
        r.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        startActivity(r);
    }
}
