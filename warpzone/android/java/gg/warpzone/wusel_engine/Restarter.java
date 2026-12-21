// SPDX-License-Identifier: GPL-3.0-or-later
package gg.warpzone.wusel_engine;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;

/** Runs in its own process (":restart"): ends the game's process, starts it again. */
public class Restarter extends Activity {
    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        int pid = getIntent().getIntExtra("pid", 0);
        Intent next = getIntent().getParcelableExtra("next");
        if (pid != 0) android.os.Process.killProcess(pid);
        if (next != null) startActivity(next);
        finish();
        Runtime.getRuntime().exit(0);
    }
}
