package prismata.platform;

import android.content.Context;
import android.graphics.Matrix;
import android.graphics.Rect;
import android.os.Build;
import android.os.Bundle;
import android.text.InputType;
import android.text.TextUtils;
import android.view.GestureDetector;
import android.view.KeyCharacterMap;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.SurfaceView;
import android.view.View;
import android.view.accessibility.AccessibilityEvent;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityNodeProvider;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.CursorAnchorInfo;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.ExtractedText;
import android.view.inputmethod.ExtractedTextRequest;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;
import android.view.inputmethod.SurroundingText;

/**
 * The one view that an application's Prismata is in. It hands on what Android
 * tells only to a view: what a keyboard does, which keys go down, and what
 * TalkBack asks. It decides nothing, and keeps no words: every question goes to
 * `android/view.rs`. Used on the main thread.
 *
 * Every place and length is in UTF-16, and every point in this view's pixels.
 */
public class PrismataView extends SurfaceView {
    /** What {@link #act} does, in the order `view.rs` reads them. */
    static final int COPY = 0, CUT = 1, PASTE = 2, ALL = 3, RETURN = 4, UNDO = 5, REDO = 6, FINISH = 7;
    /** The places in what {@link #standing} gives. */
    static final int FIELD = 0, LENGTH = 1, FROM = 2, TO = 3, COMPOSED = 4, COMPOSED_TO = 5;

    /** Which bridge is this view's. None is 0, and nothing is asked then. */
    private long bridge;
    private final InputMethodManager keyboard;
    private final GestureDetector fingers;
    private final Handles handles;
    private final boolean television;
    /** The keyboard was asked for while the window did not have the focus. */
    private boolean waiting;
    /** How the caret's place is told, and whether it goes on being told. */
    private boolean anchors;
    private ExtractedTextRequest extracted;
    private int accent;

    public PrismataView(Context context) {
        super(context);
        keyboard = context.getSystemService(InputMethodManager.class);
        television = context.getPackageManager().hasSystemFeature("android.software.leanback");
        handles = television ? null : new Handles(this);
        setFocusable(true);
        setFocusableInTouchMode(true);
        setDefaultFocusHighlightEnabled(false);
        setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_YES);
        // The system's own store of names and passwords comes with the forms.
        setImportantForAutofill(IMPORTANT_FOR_AUTOFILL_NO_EXCLUDE_DESCENDANTS);
        fingers = new GestureDetector(context, new GestureDetector.SimpleOnGestureListener() {
            @Override public boolean onDown(MotionEvent e) { return true; }
            @Override public boolean onSingleTapUp(MotionEvent e) { tapped(e.getX(), e.getY()); return true; }
            @Override public void onLongPress(MotionEvent e) {
                if (handles != null && inField(bridge, e.getX(), e.getY())) handles.held();
            }
        });
    }

    void bridge(long bridge) { this.bridge = bridge; }

    float density() { return getResources().getDisplayMetrics().density; }

    // ---------------------------------------------------------------- the text

    /** Field, length, selection from and to, composition from and to; the last two are -1 without one. */
    static native long[] standing(long bridge);
    /** The input type, the options, and whether it can only be read. Null where nothing is typed into. */
    static native int[] entry(long bridge);
    static native String words(long bridge, int from, int to);
    static native void insert(long bridge, String words);
    static native void compose(long bridge, String words);
    static native void composeAgain(long bridge, int from, int to);
    static native void select(long bridge, int from, int to);
    static native void eraseAround(long bridge, int before, int after);
    static native boolean act(long bridge, int what);
    /** Left, top and bottom of a caret at a place. */
    static native float[] caret(long bridge, int at);
    /** Left, top, right and bottom of the field. */
    static native float[] field(long bridge);
    static native int nearest(long bridge, float x, float y);
    /** Whether it meant something. */
    static native boolean key(long bridge, int code, int letter, int meta, boolean repeat, boolean remote, boolean down);

    static boolean inField(long bridge, float x, float y) {
        float[] f = field(bridge);
        return f != null && x >= f[0] && x < f[2] && y >= f[1] && y < f[3];
    }

    long bridge() { return bridge; }

    private int[] typed() {
        int[] entry = entry(bridge);
        return entry == null || entry[2] != 0 ? null : entry;
    }

    /** A field has the focus, or another one, or it asks for other keys. */
    void began() {
        if (handles != null) handles.gone();
        accent = 0;
        extracted = null;
        anchors = false;
        keyboard.restartInput(this);
        // A remote goes past a field on its way, so there the middle button opens it.
        if (typed() == null) hide(); else if (!television) show();
    }

    /** No field has it. */
    void ended() {
        if (handles != null) handles.gone();
        hide();
        keyboard.restartInput(this);
    }

    /** The application changed the words: what the keyboard knew of them is wrong. */
    void other() {
        if (handles != null) handles.gone();
        keyboard.restartInput(this);
    }

    /** Something else is selected. */
    void selected() { settle(); }

    /** The words or the field stand elsewhere on the screen. */
    void moved() {
        if (anchors) anchor();
        if (handles != null) handles.follow();
    }

    void show() {
        waiting = !hasWindowFocus();
        if (waiting) return;
        requestFocus();
        keyboard.showSoftInput(this, 0);
    }

    private void hide() {
        waiting = false;
        keyboard.hideSoftInputFromWindow(getWindowToken(), 0);
    }

    @Override public void onWindowFocusChanged(boolean has) {
        super.onWindowFocusChanged(has);
        if (has && waiting) show();
        if (!has && handles != null) handles.gone();
    }

    private void tapped(float x, float y) {
        if (!inField(bridge, x, y)) return;
        // The keyboard may have been put away with Back, and the field still has the focus.
        if (typed() != null) show();
        if (handles != null) handles.tapped();
    }

    /** What is drawn hears a finger first, and so the words are as it left them. */
    @Override public boolean dispatchTouchEvent(MotionEvent e) {
        boolean did = super.dispatchTouchEvent(e);
        return fingers.onTouchEvent(e) || did;
    }

    /** Tells the keyboard how the words are. It is told of its own changes, too: it counts on that. */
    void settle() {
        long[] now = standing(bridge);
        if (now == null) return;
        keyboard.updateSelection(this, (int) now[FROM], (int) now[TO], (int) now[COMPOSED], (int) now[COMPOSED_TO]);
        if (extracted != null) keyboard.updateExtractedText(this, extracted.token, extract(now));
        if (anchors) anchor();
    }

    private void anchor() {
        long[] now = standing(bridge);
        if (now == null) return;
        int at = (int) (now[COMPOSED] >= 0 ? now[COMPOSED] : now[TO]);
        float[] caret = caret(bridge, at);
        if (caret == null) return;
        Matrix here = new Matrix();
        int[] on = new int[2];
        getLocationOnScreen(on);
        here.setTranslate(on[0], on[1]);
        CursorAnchorInfo.Builder told = new CursorAnchorInfo.Builder()
            .setMatrix(here)
            .setSelectionRange((int) now[FROM], (int) now[TO])
            .setInsertionMarkerLocation(caret[0], caret[1], caret[2], caret[2], CursorAnchorInfo.FLAG_HAS_VISIBLE_REGION);
        if (now[COMPOSED] >= 0) {
            told.setComposingText((int) now[COMPOSED], words(bridge, (int) now[COMPOSED], (int) now[COMPOSED_TO]));
        }
        keyboard.updateCursorAnchorInfo(this, told.build());
    }

    private ExtractedText extract(long[] now) {
        ExtractedText all = new ExtractedText();
        all.text = words(bridge, 0, (int) now[LENGTH]);
        all.partialStartOffset = -1;
        all.partialEndOffset = -1;
        all.selectionStart = (int) now[FROM];
        all.selectionEnd = (int) now[TO];
        return all;
    }

    @Override public boolean onCheckIsTextEditor() { return typed() != null; }

    @Override public InputConnection onCreateInputConnection(EditorInfo info) {
        int[] entry = typed();
        long[] now = standing(bridge);
        if (entry == null || now == null) return null;
        info.inputType = entry[0];
        info.imeOptions = entry[1];
        info.initialSelStart = (int) now[FROM];
        info.initialSelEnd = (int) now[TO];
        Typist typist = new Typist(now[FIELD]);
        info.initialCapsMode = typist.getCursorCapsMode(entry[0]);
        if (Build.VERSION.SDK_INT >= 30) info.setInitialSurroundingText(words(bridge, 0, (int) now[LENGTH]));
        return typist;
    }

    /** What a keyboard types through, for one field. */
    private final class Typist extends BaseInputConnection {
        private final long field;
        private int depth;

        Typist(long field) { super(PrismataView.this, true); this.field = field; }

        /** How the words are, while they are still this field's: Android closes a connection late. */
        private long[] now() {
            long[] now = standing(bridge);
            return now != null && now[FIELD] == field ? now : null;
        }

        /** What a finger asked for goes as soon as something is typed. */
        private boolean types(Runnable change) {
            if (handles != null && now() != null) handles.gone();
            return does(change);
        }

        private boolean does(Runnable change) {
            if (now() == null) return false;
            change.run();
            if (depth == 0) settle();
            return true;
        }

        @Override public boolean beginBatchEdit() { depth++; return true; }
        @Override public boolean endBatchEdit() {
            if (depth > 0 && --depth == 0 && now() != null) settle();
            return depth > 0;
        }

        /** Puts the caret where a keyboard counts it from the words that it put at `start`. */
        private void go(int start, String words, int by) {
            if (by == 1) return;
            long[] now = now();
            if (now == null) return;
            int at = by > 0 ? start + words.length() + by - 1 : start + by;
            at = Math.max(0, Math.min((int) now[LENGTH], at));
            select(bridge, at, at);
        }
        private int start(long[] now) { return (int) (now[COMPOSED] >= 0 ? now[COMPOSED] : now[FROM]); }

        @Override public boolean commitText(CharSequence text, int by) {
            return types(() -> { int from = start(now()); insert(bridge, text.toString()); go(from, text.toString(), by); });
        }
        @Override public boolean setComposingText(CharSequence text, int by) {
            return types(() -> { int from = start(now()); compose(bridge, text.toString()); go(from, text.toString(), by); });
        }
        @Override public boolean setComposingRegion(int from, int to) {
            return does(() -> composeAgain(bridge, Math.max(0, Math.min(from, to)), Math.max(0, Math.max(from, to))));
        }
        @Override public boolean finishComposingText() { return does(() -> act(bridge, FINISH)); }
        @Override public boolean setSelection(int from, int to) {
            long[] now = now();
            // Past the end is Android's word for a keyboard that is behind.
            if (now == null || from < 0 || to < 0 || from > now[LENGTH] || to > now[LENGTH]) return now != null;
            return does(() -> select(bridge, from, to));
        }
        @Override public boolean deleteSurroundingText(int before, int after) {
            return types(() -> eraseAround(bridge, Math.max(0, before), Math.max(0, after)));
        }
        @Override public boolean deleteSurroundingTextInCodePoints(int before, int after) {
            long[] now = now();
            if (now == null) return false;
            int from = start(now), to = (int) (now[COMPOSED] >= 0 ? now[COMPOSED_TO] : now[TO]);
            String left = words(bridge, Math.max(0, from - 2 * Math.max(0, before)), from);
            String right = words(bridge, to, to + 2 * Math.max(0, after));
            int l = left.length(), r = 0;
            for (int i = 0; i < before && l > 0; i++) l = left.offsetByCodePoints(l, -1);
            for (int i = 0; i < after && r < right.length(); i++) r = right.offsetByCodePoints(r, 1);
            return deleteSurroundingText(left.length() - l, r);
        }
        @Override public boolean performEditorAction(int action) { return does(() -> act(bridge, RETURN)); }
        @Override public boolean performContextMenuAction(int id) {
            int what = what(id);
            return what >= 0 && does(() -> act(bridge, what));
        }

        @Override public CharSequence getTextBeforeCursor(int most, int flags) {
            long[] now = now();
            if (now == null) return null;
            String words = words(bridge, Math.max(0, (int) now[FROM] - Math.max(0, most)), (int) now[FROM]);
            // One that began inside a letter of two units has all of it.
            return words.length() > most ? words.substring(Math.min(2, words.length())) : words;
        }
        @Override public CharSequence getTextAfterCursor(int most, int flags) {
            long[] now = now();
            return now == null ? null : words(bridge, (int) now[TO], (int) now[TO] + Math.max(0, most));
        }
        @Override public CharSequence getSelectedText(int flags) {
            long[] now = now();
            return now == null || now[FROM] == now[TO] ? null : words(bridge, (int) now[FROM], (int) now[TO]);
        }
        @Override public SurroundingText getSurroundingText(int before, int after, int flags) {
            long[] now = now();
            if (now == null || Build.VERSION.SDK_INT < 31) return null;
            CharSequence left = getTextBeforeCursor(before, flags);
            int from = (int) now[FROM] - left.length();
            String all = words(bridge, from, (int) now[TO] + Math.max(0, after));
            return new SurroundingText(all, left.length(), (int) now[TO] - from, from);
        }
        @Override public int getCursorCapsMode(int asked) {
            int[] entry = entry(bridge);
            long[] now = now();
            if (entry == null || now == null || (entry[0] & InputType.TYPE_MASK_CLASS) != InputType.TYPE_CLASS_TEXT) return 0;
            String before = words(bridge, Math.max(0, (int) now[FROM] - 256), (int) now[FROM]);
            return TextUtils.getCapsMode(before, before.length(), asked & entry[0]);
        }
        @Override public ExtractedText getExtractedText(ExtractedTextRequest request, int flags) {
            long[] now = now();
            if (now == null) return null;
            if ((flags & GET_EXTRACTED_TEXT_MONITOR) != 0) extracted = request;
            return extract(now);
        }
        @Override public boolean requestCursorUpdates(int mode) {
            if (now() == null) return false;
            anchors = (mode & CURSOR_UPDATE_MONITOR) != 0;
            if ((mode & CURSOR_UPDATE_IMMEDIATE) != 0) anchor();
            return true;
        }
    }

    static int what(int id) {
        if (id == android.R.id.copy) return COPY;
        if (id == android.R.id.cut) return CUT;
        if (id == android.R.id.paste || id == android.R.id.pasteAsPlainText) return PASTE;
        if (id == android.R.id.selectAll) return ALL;
        if (id == android.R.id.undo) return UNDO;
        return id == android.R.id.redo ? REDO : -1;
    }

    // ---------------------------------------------------------------- the keys

    private boolean pressed(int code, KeyEvent e, boolean down) {
        boolean remote = e.isFromSource(android.view.InputDevice.SOURCE_DPAD) && !e.isFromSource(android.view.InputDevice.SOURCE_KEYBOARD) || television && isDpad(code);
        int letter = e.getUnicodeChar(e.getMetaState() & ~KeyEvent.META_CTRL_MASK & ~KeyEvent.META_META_MASK);
        return key(bridge, code, (letter & KeyCharacterMap.COMBINING_ACCENT) != 0 ? 0 : letter, e.getMetaState(), e.getRepeatCount() > 0, remote, down);
    }

    private static boolean isDpad(int code) {
        return code >= KeyEvent.KEYCODE_DPAD_UP && code <= KeyEvent.KEYCODE_DPAD_CENTER || code == KeyEvent.KEYCODE_BACK;
    }

    @Override public boolean onKeyDown(int code, KeyEvent e) {
        if (handles != null) handles.gone();
        if (pressed(code, e, true)) { settle(); return true; }
        if (typed() == null) return super.onKeyDown(code, e);
        if (television && (code == KeyEvent.KEYCODE_DPAD_CENTER || code == KeyEvent.KEYCODE_ENTER)) { show(); return true; }
        if (e.isCtrlPressed() || e.isMetaPressed()) return super.onKeyDown(code, e);
        int letter = e.getUnicodeChar();
        if ((letter & KeyCharacterMap.COMBINING_ACCENT) != 0) { accent = letter & KeyCharacterMap.COMBINING_ACCENT_MASK; return true; }
        if (letter == 0 || Character.isISOControl(letter)) return super.onKeyDown(code, e);
        int both = accent == 0 ? 0 : KeyCharacterMap.getDeadChar(accent, letter);
        accent = 0;
        insert(bridge, new String(Character.toChars(both == 0 ? letter : both)));
        settle();
        return true;
    }

    @Override public boolean onKeyUp(int code, KeyEvent e) { return pressed(code, e, false) || super.onKeyUp(code, e); }

    // ------------------------------------------------------------- read aloud

    static native AccessibilityNodeInfo node(long bridge, PrismataView view, int id);
    static native AccessibilityNodeInfo focused(long bridge, PrismataView view, int kind);
    static native boolean perform(long bridge, PrismataView view, int id, int action, Bundle with);
    static native boolean hover(long bridge, PrismataView view, int action, float x, float y);

    private final AccessibilityNodeProvider reader = new AccessibilityNodeProvider() {
        @Override public AccessibilityNodeInfo createAccessibilityNodeInfo(int id) { return node(bridge, PrismataView.this, id); }
        @Override public AccessibilityNodeInfo findFocus(int kind) { return focused(bridge, PrismataView.this, kind); }
        @Override public boolean performAction(int id, int action, Bundle with) { return perform(bridge, PrismataView.this, id, action, with); }
    };

    @Override public AccessibilityNodeProvider getAccessibilityNodeProvider() { return bridge == 0 ? null : reader; }

    @Override public boolean dispatchHoverEvent(MotionEvent e) {
        return bridge != 0 && hover(bridge, this, e.getAction(), e.getX(), e.getY()) || super.dispatchHoverEvent(e);
    }

    /** What a node is besides what the adapter says of it. The order is that of `Extra` in `reader.rs`. */
    static final int HEADING = 1, PRESSED_LONG = 2, OPENS = 4, CLOSES = 8, WRONG = 16, REQUIRED = 32, EDITS = 64, COPIES = 128, SELECTED = 256, PARTLY = 512, CHOSEN = 1024;

    /** Adds to a node what AccessKit's adapter leaves out. */
    void add(AccessibilityNodeInfo to, int is, int[] set, String kind, String hint, String state, String pane, int first, String[] acts) {
        boolean has = (is & SELECTED) != 0;
        if (Build.VERSION.SDK_INT >= 28) {
            to.setHeading((is & HEADING) != 0);
            if (pane != null) to.setPaneTitle(pane);
        }
        if (set[0] > 0) to.setCollectionInfo(AccessibilityNodeInfo.CollectionInfo.obtain(set[0], set[1], false, set[2]));
        if (set[3] >= 0) to.setCollectionItemInfo(AccessibilityNodeInfo.CollectionItemInfo.obtain(set[3], 1, set[4], 1, false, has));
        if (kind != null) to.setClassName(kind);
        if ((is & EDITS) != 0 || (is & COPIES) != 0) {
            // As Android's own: what is typed is its words, and what it is called is its hint.
            CharSequence name = to.getContentDescription();
            CharSequence said = hint == null ? name : name == null ? hint : name + ", " + hint;
            to.setContentDescription(null);
            to.setHintText(said);
            // The letters of a password are counted aloud, and those of its hint are not its own.
            if (TextUtils.isEmpty(to.getText()) && !to.isPassword()) { to.setText(said); to.setShowingHintText(true); }
            // With words in it TalkBack reads only those, and not which field it is.
            else if (Build.VERSION.SDK_INT >= 30 && !to.isPassword()) to.setStateDescription(said);
            boolean edits = (is & EDITS) != 0, some = (is & CHOSEN) != 0 && !to.isPassword();
            // TalkBack says that there is something to be done, so only what can be done now is there.
            if (some) to.addAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_COPY);
            if (some && edits) to.addAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_CUT);
            if (edits && to.isFocused() && Board.has(getContext())) to.addAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_PASTE);
            if (edits) to.addAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_SET_TEXT);
        } else if (state != null && Build.VERSION.SDK_INT < 30) {
            to.setContentDescription(to.getContentDescription() + ", " + state);
        } else if (hint != null) {
            to.setHintText(hint);
        }
        if ((is & WRONG) != 0) { to.setContentInvalid(true); to.setError(hint); }
        if (state != null && Build.VERSION.SDK_INT >= 30) to.setStateDescription(state);
        if (Build.VERSION.SDK_INT >= 36) {
            if ((is & REQUIRED) != 0) to.setFieldRequired(true);
            if ((is & PARTLY) != 0) to.setChecked(AccessibilityNodeInfo.CHECKED_STATE_PARTIAL);
            if ((is & OPENS) != 0) to.setExpandedState(AccessibilityNodeInfo.EXPANDED_STATE_COLLAPSED);
            if ((is & CLOSES) != 0) to.setExpandedState(AccessibilityNodeInfo.EXPANDED_STATE_FULL);
        }
        if ((is & OPENS) != 0) to.addAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_EXPAND);
        if ((is & CLOSES) != 0) to.addAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_COLLAPSE);
        if ((is & PRESSED_LONG) != 0) { to.setLongClickable(true); to.addAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_LONG_CLICK); }
        to.addAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_SHOW_ON_SCREEN);
        for (int i = 0; i < acts.length; i++) to.addAction(new AccessibilityNodeInfo.AccessibilityAction(first + i, acts[i]));
        // What is scrolled away is not seen, and TalkBack scrolls to it.
        Rect at = new Rect(), here = new Rect();
        to.getBoundsInScreen(at);
        int[] on = new int[2];
        getLocationOnScreen(on);
        here.set(on[0], on[1], on[0] + getWidth(), on[1] + getHeight());
        if (!Rect.intersects(at, here)) to.setVisibleToUser(false);
    }

    String wanted(Bundle with) {
        CharSequence words = with == null ? null : with.getCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE);
        return words == null ? "" : words.toString();
    }

    /** Says something that nobody asked for. */
    @SuppressWarnings("deprecation")
    void say(String words) { announceForAccessibility(words); }
}
