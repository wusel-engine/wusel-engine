package gg.warpzone.wusel_engine;

import android.app.Activity;
import android.content.Context;
import android.graphics.Rect;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.ResultReceiver;
import android.os.SystemClock;
import android.text.Editable;
import android.text.InputFilter;
import android.text.InputType;
import android.text.TextWatcher;
import android.view.KeyEvent;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsAnimation;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputConnectionWrapper;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;
import android.widget.FrameLayout;
import java.util.List;

/**
 * The system's keyboard on the screen. The game draws its fields itself, so there is a field here
 * that nobody sees, with the same text: the keyboard writes, corrects and swipes in that one, and
 * the native side asks once per picture what has changed (take()). It also hears how much of the
 * window the keyboard covers, and when somebody puts it away.
 *
 * (The same file is in both apps, with another package.)
 */
final class Keyboard {
    /** Kinds of fields, as the native side counts them. */
    private static final int WORDS = 0, CODE = 1, SECRET = 2;
    /** So long the keyboard may be gone before it counts as put away, in ms. */
    private static final int GONE = 250;

    private final Activity activity;
    private final Handler handler = new Handler(Looper.getMainLooper());
    private Field field;
    /** Somebody writes; for which field, and how often its text has changed since. */
    private boolean wanted;
    private int turn, seen;
    private boolean done, closed;
    /** We change the text, not the keyboard. */
    private boolean ours;
    /** It is there now, and has been for this field. */
    private boolean visible, was;
    /** Pixels of the window that are under it. */
    private int covered;
    /** It moves: its pictures say where it is, not the place it goes to. */
    private boolean moves;
    /** The system says that it is there, but not how high it is. */
    private boolean unknown;
    /** Until then a keyboard that is gone comes back by itself: the screen was turned. */
    private long turning;
    /** How often it was asked for since the last field began. */
    private int asked;
    /** What the native side has not heard yet. */
    private String news;

    Keyboard(Activity activity) {
        this.activity = activity;
    }

    // ---- the native side, on its own thread ----

    /** The first line: turn, changes, done, closed, pixels covered. Then the text. null: as before. */
    synchronized String take() {
        String s = news;
        news = null;
        return s;
    }

    void show(String text, int turn, int most, int kind) {
        activity.runOnUiThread(() -> begin(text, turn, most, kind));
    }

    /** The game's field has another text, unless something was written since. */
    void correct(String text, int turn, int seen) {
        activity.runOnUiThread(() -> {
            if (wanted && this.turn == turn && this.seen == seen) put(text);
        });
    }

    void hide() {
        activity.runOnUiThread(this::end);
    }

    // ---- the window ----

    /** It has the focus again, or not any more. */
    void focused(boolean focus) {
        if (focus && wanted) {
            asked = 0;
            ask();
        }
    }

    void turned() {
        turning = SystemClock.uptimeMillis() + 1500;
        if (wanted) {
            asked = 0;
            handler.postDelayed(this::ask, 700);
        }
    }

    // ---- everything else is on the window's thread ----

    private void begin(String text, int turn, int most, int kind) {
        if (field == null) make();
        wanted = true;
        this.turn = turn;
        seen = 0;
        done = closed = false;
        was = visible;
        ours = true;
        field.setFilters(most > 0 ? new InputFilter[] {new InputFilter.LengthFilter(most)} : new InputFilter[0]);
        int type = InputType.TYPE_CLASS_TEXT;
        if (kind == SECRET) type |= InputType.TYPE_TEXT_VARIATION_PASSWORD;
        else if (kind == CODE) type |= InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS | InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD;
        else type |= InputType.TYPE_TEXT_FLAG_CAP_SENTENCES | InputType.TYPE_TEXT_FLAG_AUTO_CORRECT;
        int options = EditorInfo.IME_ACTION_DONE | EditorInfo.IME_FLAG_NO_EXTRACT_UI | EditorInfo.IME_FLAG_NO_FULLSCREEN;
        if (kind == SECRET) options |= EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING;
        field.setImeOptions(options);
        field.setInputType(type);
        ours = false;
        put(text);
        field.setFocusable(true);
        field.setFocusableInTouchMode(true);
        field.requestFocus();
        asked = 0;
        ask();
        say();
    }

    private void end() {
        if (!wanted) return;
        wanted = false;
        handler.removeCallbacks(gone);
        manager().hideSoftInputFromWindow(field.getWindowToken(), 0);
        // (the window's own view has the focus again)
        field.setFocusable(false);
        if (unknown) {
            unknown = false;
            covered = 0;
        }
        look();
        say();
    }

    /** Another text; the keyboard forgets what it was about to correct. */
    private void put(String text) {
        ours = true;
        Editable now = field.getText();
        now.replace(0, now.length(), text);
        field.setSelection(field.length());
        ours = false;
        manager().restartInput(field);
    }

    private InputMethodManager manager() {
        return (InputMethodManager) activity.getSystemService(Context.INPUT_METHOD_SERVICE);
    }

    /** Again until it is there: a view that has just got the focus is often refused. */
    private void ask() {
        if (!wanted || visible || asked >= 8 || !activity.hasWindowFocus()) return;
        asked++;
        manager().showSoftInput(field, 0, new ResultReceiver(handler) {
            @Override
            protected void onReceiveResult(int result, Bundle data) {
                boolean shown = result == InputMethodManager.RESULT_SHOWN || result == InputMethodManager.RESULT_UNCHANGED_SHOWN;
                if (shown && Build.VERSION.SDK_INT < 30) handler.postDelayed(Keyboard.this::suppose, 600);
            }
        });
        handler.postDelayed(this::ask, 120L * asked);
    }

    /** The native side is to hear how things are. */
    private synchronized void say() {
        news = turn + " " + seen + " " + (done ? 1 : 0) + " " + (closed ? 1 : 0) + " " + covered + "\n"
            + (field == null ? "" : field.getText().toString());
    }

    private void finish() {
        if (!wanted || done) return;
        done = true;
        say();
    }

    // ---- how much of the window it covers ----

    private void make() {
        field = new Field(activity);
        activity.addContentView(field, new FrameLayout.LayoutParams(1, 1));
        View decor = activity.getWindow().getDecorView();
        if (Build.VERSION.SDK_INT >= 30) {
            decor.setOnApplyWindowInsetsListener((v, insets) -> {
                if (!moves) look(insets);
                return v.onApplyWindowInsets(insets);
            });
            Moves.follow(this, decor);
        } else {
            // (else the visible part of the window does not tell; nothing is moved, the field is at the top)
            activity.getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_PAN);
            decor.getViewTreeObserver().addOnGlobalLayoutListener(this::look);
        }
    }

    /** Older systems say it with their layout, and not always then. */
    private final Runnable again = this::look;

    private void look() {
        View decor = activity.getWindow().getDecorView();
        if (Build.VERSION.SDK_INT >= 30) {
            WindowInsets insets = decor.getRootWindowInsets();
            if (insets != null && !moves) look(insets);
            return;
        }
        Rect seen = new Rect();
        decor.getWindowVisibleDisplayFrame(seen);
        int[] at = new int[2];
        decor.getLocationOnScreen(at);
        int high = decor.getHeight(), under = Math.max(0, at[1] + high - seen.bottom);
        // (less than that are the buttons of the system)
        boolean there = under > high / 6;
        if (there) unknown = false;
        if (there || !unknown) now(there, there ? under : 0);
        handler.removeCallbacks(again);
        if (wanted || covered > 0) handler.postDelayed(again, 100);
    }

    private void look(WindowInsets insets) {
        now(insets.isVisible(WindowInsets.Type.ime()), insets.getInsets(WindowInsets.Type.ime()).bottom);
    }

    /** It is there, but nobody says how high: half of the window is on the safe side. */
    private void suppose() {
        look();
        if (!wanted || visible) return;
        unknown = true;
        now(true, activity.getWindow().getDecorView().getHeight() / 2);
    }

    private void now(boolean there, int under) {
        if (there == visible && under == covered) return;
        if (there != visible) {
            visible = there;
            was |= there;
            handler.removeCallbacks(gone);
            if (!there && was && wanted) handler.postDelayed(gone, GONE);
        }
        covered = under;
        say();
    }

    /** Whether somebody has put it away: not if the window lost it or the screen was turned. */
    private final Runnable gone = new Runnable() {
        @Override
        public void run() {
            if (!wanted || visible || done) return;
            long left = turning - SystemClock.uptimeMillis();
            if (left > 0) {
                handler.postDelayed(this, left);
            } else if (activity.hasWindowFocus()) {
                closed = true;
                say();
            }
        }
    };

    /** While it moves in or out (Android 11 and newer). */
    private static final class Moves extends WindowInsetsAnimation.Callback {
        private final Keyboard k;

        private Moves(Keyboard k) {
            super(DISPATCH_MODE_CONTINUE_ON_SUBTREE);
            this.k = k;
        }

        static void follow(Keyboard k, View decor) {
            decor.setWindowInsetsAnimationCallback(new Moves(k));
        }

        private static boolean isOurs(WindowInsetsAnimation a) {
            return (a.getTypeMask() & WindowInsets.Type.ime()) != 0;
        }

        @Override
        public void onPrepare(WindowInsetsAnimation a) {
            k.moves |= isOurs(a);
        }

        @Override
        public WindowInsets onProgress(WindowInsets insets, List<WindowInsetsAnimation> all) {
            for (WindowInsetsAnimation a : all) {
                if (isOurs(a)) k.now(k.visible, insets.getInsets(WindowInsets.Type.ime()).bottom);
            }
            return insets;
        }

        @Override
        public void onEnd(WindowInsetsAnimation a) {
            if (!isOurs(a)) return;
            k.moves = false;
            k.look();
        }
    }

    /** What the keyboard writes in. */
    private final class Field extends EditText implements TextWatcher {
        Field(Context context) {
            super(context);
            setCursorVisible(false);
            setAlpha(0);
            setPadding(0, 0, 0, 0);
            setFocusable(false);
            setImportantForAutofill(IMPORTANT_FOR_AUTOFILL_NO);
            setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
            addTextChangedListener(this);
            setOnEditorActionListener((view, action, event) -> {
                finish();
                return true;
            });
        }

        @Override
        public InputConnection onCreateInputConnection(EditorInfo info) {
            InputConnection to = super.onCreateInputConnection(info);
            if (to == null) return null;
            return new InputConnectionWrapper(to, true) {
                /** Some keyboards press keys instead. They must not go to the game as well. */
                @Override
                public boolean sendKeyEvent(KeyEvent event) {
                    int code = event.getKeyCode();
                    if (code == KeyEvent.KEYCODE_ENTER || code == KeyEvent.KEYCODE_NUMPAD_ENTER) {
                        if (event.getAction() == KeyEvent.ACTION_DOWN) finish();
                        return true;
                    }
                    if (code == KeyEvent.KEYCODE_BACK) return super.sendKeyEvent(event);
                    dispatchKeyEvent(event);
                    return true;
                }
            };
        }

        @Override
        public boolean onKeyPreIme(int code, KeyEvent event) {
            // where nobody says how high the keyboard is, this is all there is to hear of its end
            if (code == KeyEvent.KEYCODE_BACK && event.getAction() == KeyEvent.ACTION_UP && unknown) {
                unknown = false;
                now(false, 0);
            }
            return super.onKeyPreIme(code, event);
        }

        @Override
        public void beforeTextChanged(CharSequence s, int start, int count, int after) {
        }

        @Override
        public void onTextChanged(CharSequence s, int start, int before, int count) {
        }

        @Override
        public void afterTextChanged(Editable s) {
            if (ours || !wanted) return;
            seen++;
            say();
        }
    }
}
