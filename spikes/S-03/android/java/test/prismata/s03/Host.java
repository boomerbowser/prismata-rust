package test.prismata.s03;

import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.graphics.Matrix;
import android.graphics.Rect;
import android.os.Bundle;
import android.text.Editable;
import android.text.InputType;
import android.text.Selection;
import android.text.SpannableStringBuilder;
import android.view.ActionMode;
import android.view.GestureDetector;
import android.view.KeyEvent;
import android.view.Menu;
import android.view.MenuItem;
import android.view.MotionEvent;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;
import android.view.WindowInsets;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityNodeProvider;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.CursorAnchorInfo;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.ExtractedText;
import android.view.inputmethod.ExtractedTextRequest;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;

/** The one view of the hand-written route: pixels, accessibility and text entry, all handed to Rust. */
public final class Host extends SurfaceView implements SurfaceHolder.Callback {
    static native void start(Host view, float density);
    static native void surface(Host view, Surface surface, int width, int height, int top);
    static native void touch(Host view, float x, float y, boolean held);
    /** The keyboard's edit: the whole text, the selection and the composition, in UTF-16 units. */
    static native void typed(Host view, String text, int from, int to, int composingFrom, int composingTo);
    static native void draw();
    static native String text();
    /** Selection from and to, whether the field wants the keyboard, and the caret's x, top and bottom. */
    static native int[] state();
    static native AccessibilityNodeInfo node(Host view, int id);
    static native AccessibilityNodeInfo focused(Host view, int type);
    static native boolean perform(Host view, int id, int action, Bundle arguments);
    static native boolean hover(Host view, int action, float x, float y);
    static native void say(String what, String detail);
    /** A direction, the centre button (0) or Back (4). Returns whether the library kept it. */
    static native boolean remote(Host view, int button);

    private final InputMethodManager keyboard;
    private final boolean television;
    private boolean listening;
    private final android.window.OnBackInvokedCallback back = () -> { say("remote", "back, from the system"); remote(this, 4); };
    private void type() { shown = true; requestFocus(); keyboard.restartInput(this); say("keyboard", "asked for: " + keyboard.showSoftInput(this, 0)); }
    private final Editable edited = new SpannableStringBuilder();
    private final GestureDetector gestures;
    private ActionMode menu;
    private boolean shown;
    private int top;
    private boolean anchors;

    Host(Context c) {
        super(c);
        keyboard = c.getSystemService(InputMethodManager.class);
        television = c.getPackageManager().hasSystemFeature("android.software.leanback") || ((Activity) c).getIntent().getBooleanExtra("television", false);
        say("system", "television " + television + ", " + android.os.Build.MODEL + ", Android " + android.os.Build.VERSION.RELEASE);
        setDefaultFocusHighlightEnabled(false); setFocusable(true); setFocusableInTouchMode(true);
        gestures = new GestureDetector(c, new GestureDetector.SimpleOnGestureListener() {
            @Override public boolean onDown(MotionEvent e) { return true; }
            @Override public boolean onSingleTapUp(MotionEvent e) { close(); touch(Host.this, e.getX(), e.getY(), false); return true; }
            @Override public void onLongPress(MotionEvent e) { touch(Host.this, e.getX(), e.getY(), true); if (state()[2] == 1) open(); }
        });
        start(this, c.getResources().getDisplayMetrics().density);
        getHolder().addCallback(this);
        requestFocus();
    }

    @Override public void surfaceCreated(SurfaceHolder h) { say("surface", "created"); }
    @Override public void surfaceChanged(SurfaceHolder h, int format, int w, int height) { surface(this, h.getSurface(), w, height, top); }
    @Override public void surfaceDestroyed(SurfaceHolder h) { surface(this, null, 0, 0, 0); }
    @Override public WindowInsets onApplyWindowInsets(WindowInsets i) {
        android.graphics.Insets bars = i.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout()), ime = i.getInsets(WindowInsets.Type.ime());
        say("insets", "bars " + bars + " keyboard " + ime.bottom);
        if (bars.top != top) { top = bars.top; if (getHolder().getSurface().isValid()) surface(this, getHolder().getSurface(), getWidth(), getHeight(), top); }
        return i;
    }
    @Override public void onWindowFocusChanged(boolean on) { super.onWindowFocusChanged(on); say("window focus", "" + on); if (on) { shown = false; settle(); } }
    @Override public boolean onTouchEvent(MotionEvent e) { return gestures.onTouchEvent(e) || super.onTouchEvent(e); }

    private boolean due;
    void frame() { if (!due) { due = true; postOnAnimation(() -> { due = false; draw(); }); } }
    /** Called by Rust after any change of its own: the keyboard is told what the text is now. */
    void settle() {
        int[] s = state(); String t = text();
        boolean composing = BaseInputConnection.getComposingSpanStart(edited) >= 0;
        if (!t.contentEquals(edited)) { edited.replace(0, edited.length(), t); BaseInputConnection.removeComposingSpans(edited); if (composing || shown) keyboard.restartInput(this); }
        if (Selection.getSelectionStart(edited) != s[0] || Selection.getSelectionEnd(edited) != s[1]) Selection.setSelection(edited, s[0], s[1]);
        report();
        // Since Android 16 Back is no key: the system asks whoever is registered, and leaves the application if nobody is.
        boolean open = s[6] == 1;
        if (open != listening) { listening = open; var to = ((Activity) getContext()).getOnBackInvokedDispatcher(); if (open) to.registerOnBackInvokedCallback(android.window.OnBackInvokedDispatcher.PRIORITY_OVERLAY, back); else to.unregisterOnBackInvokedCallback(back); }
        boolean wants = s[2] == 1;
        if (wants && !shown && television) return;
        if (wants != shown) {
            shown = wants;
            if (wants) { requestFocus(); keyboard.restartInput(this); say("keyboard", "asked for: " + keyboard.showSoftInput(this, 0)); }
            else { keyboard.hideSoftInputFromWindow(getWindowToken(), 0); keyboard.restartInput(this); close(); }
        }
    }
    private void report() {
        keyboard.updateSelection(this, Selection.getSelectionStart(edited), Selection.getSelectionEnd(edited), BaseInputConnection.getComposingSpanStart(edited), BaseInputConnection.getComposingSpanEnd(edited));
        if (anchors) { int[] s = state(); Matrix m = new Matrix(); int[] at = new int[2]; getLocationOnScreen(at); m.setTranslate(at[0], at[1]);
            keyboard.updateCursorAnchorInfo(this, new CursorAnchorInfo.Builder().setMatrix(m).setSelectionRange(s[0], s[1]).setInsertionMarkerLocation(s[3], s[4], s[5], s[5], CursorAnchorInfo.FLAG_HAS_VISIBLE_REGION).build()); }
    }
    private void sync(String how) { say("connection", how); typed(this, edited.toString(), Selection.getSelectionStart(edited), Selection.getSelectionEnd(edited), BaseInputConnection.getComposingSpanStart(edited), BaseInputConnection.getComposingSpanEnd(edited)); report(); }

    @Override public boolean onCheckIsTextEditor() { return state()[2] == 1; }
    @Override public InputConnection onCreateInputConnection(EditorInfo e) {
        int[] s = state(); if (s[2] != 1) return null;
        e.inputType = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES | InputType.TYPE_TEXT_FLAG_AUTO_CORRECT; e.imeOptions = EditorInfo.IME_ACTION_DONE | EditorInfo.IME_FLAG_NO_FULLSCREEN;
        e.initialSelStart = Selection.getSelectionStart(edited); e.initialSelEnd = Selection.getSelectionEnd(edited); e.setInitialSurroundingText(edited);
        say("connection", "made");
        return new Connection();
    }
    private final class Connection extends BaseInputConnection {
        private int depth;
        Connection() { super(Host.this, true); }
        @Override public Editable getEditable() { return edited; }
        @Override public boolean beginBatchEdit() { depth++; return true; }
        @Override public boolean endBatchEdit() { if (depth > 0) depth--; if (depth == 0) sync("edit"); return depth > 0; }
        @Override public boolean commitText(CharSequence t, int at) { say("asked", "commit '" + t + "'"); beginBatchEdit(); boolean r = super.commitText(t, at); endBatchEdit(); return r; }
        @Override public boolean setComposingText(CharSequence t, int at) { say("asked", "compose '" + t + "'"); beginBatchEdit(); boolean r = super.setComposingText(t, at); endBatchEdit(); return r; }
        @Override public boolean setComposingRegion(int a, int b) { say("asked", "compose " + a + ".." + b); beginBatchEdit(); boolean r = super.setComposingRegion(a, b); endBatchEdit(); return r; }
        @Override public boolean finishComposingText() { say("asked", "finish"); beginBatchEdit(); boolean r = super.finishComposingText(); endBatchEdit(); return r; }
        @Override public boolean setSelection(int a, int b) { say("asked", "select " + a + ".." + b); beginBatchEdit(); boolean r = super.setSelection(a, b); endBatchEdit(); return r; }
        @Override public boolean deleteSurroundingText(int a, int b) { say("asked", "delete " + a + " before, " + b + " after"); beginBatchEdit(); boolean r = super.deleteSurroundingText(a, b); endBatchEdit(); return r; }
        @Override public boolean performEditorAction(int a) { say("asked", "action " + a); return true; }
        @Override public boolean performContextMenuAction(int id) { return menuAction(id); }
        @Override public boolean requestCursorUpdates(int mode) { say("asked", "caret place " + mode); anchors = (mode & CURSOR_UPDATE_MONITOR) != 0; boolean was = anchors; anchors = true; report(); anchors = was; return true; }
        @Override public ExtractedText getExtractedText(ExtractedTextRequest r, int flags) { ExtractedText x = new ExtractedText(); x.text = edited.toString(); x.partialStartOffset = -1; x.partialEndOffset = -1; x.selectionStart = Selection.getSelectionStart(edited); x.selectionEnd = Selection.getSelectionEnd(edited); return x; }
        @Override public boolean sendKeyEvent(KeyEvent e) { if (e.getAction() == KeyEvent.ACTION_DOWN) onKeyDown(e.getKeyCode(), e); return true; }
    }
    /** A keyboard with keys, and the few keys an on-screen one still sends. */
    /** Android TV 16 still sends Back as a key. It counts when it is let go: acting on the press leaves the release to close the application. */
    private boolean backDown;
    @Override public boolean onKeyUp(int code, KeyEvent e) {
        if (code == KeyEvent.KEYCODE_BACK && backDown) { backDown = false; say("remote", "back, let go"); remote(this, 4); return true; }
        return super.onKeyUp(code, e);
    }
    @Override public boolean onKeyDown(int code, KeyEvent e) {
        if (code == KeyEvent.KEYCODE_BACK) { backDown = listening; return backDown || super.onKeyDown(code, e); }
        int button = switch (code) { case KeyEvent.KEYCODE_DPAD_CENTER, KeyEvent.KEYCODE_ENTER -> 0; case KeyEvent.KEYCODE_DPAD_UP -> 1; case KeyEvent.KEYCODE_DPAD_DOWN -> 2; case KeyEvent.KEYCODE_BACK -> 4; case KeyEvent.KEYCODE_DPAD_LEFT -> 5; case KeyEvent.KEYCODE_DPAD_RIGHT -> 6; default -> -1; };
        // Left and right belong to the text while it is being typed, and to the focus otherwise.
        if (button >= 0 && !(shown && button > 4)) {
            if (button == 0 && e.getRepeatCount() > 0) return true;
            say("remote", KeyEvent.keyCodeToString(code)); if (button == 0 && state()[2] == 1) { type(); return true; }
            if (remote(this, button)) return true; return super.onKeyDown(code, e);
        }
        if (state()[2] != 1) return super.onKeyDown(code, e);
        int a = Selection.getSelectionStart(edited), b = Selection.getSelectionEnd(edited);
        if (code == KeyEvent.KEYCODE_DEL) { if (a != b) edited.delete(Math.min(a, b), Math.max(a, b)); else if (a > 0) edited.delete(android.text.TextUtils.getOffsetBefore(edited, a), a); sync("key"); return true; }
        if (code == KeyEvent.KEYCODE_DPAD_LEFT || code == KeyEvent.KEYCODE_DPAD_RIGHT) { int n = code == KeyEvent.KEYCODE_DPAD_LEFT ? Math.max(0, b - 1) : Math.min(edited.length(), b + 1); Selection.setSelection(edited, n); sync("key"); return true; }
        int c = e.getUnicodeChar(); if (c == 0 || (c & android.view.KeyCharacterMap.COMBINING_ACCENT) != 0) return super.onKeyDown(code, e);
        edited.replace(Math.min(a, b), Math.max(a, b), new String(Character.toChars(c))); sync("key"); return true;
    }

    private boolean menuAction(int id) {
        ClipboardManager clip = getContext().getSystemService(ClipboardManager.class); int a = Math.min(Selection.getSelectionStart(edited), Selection.getSelectionEnd(edited)), b = Math.max(Selection.getSelectionStart(edited), Selection.getSelectionEnd(edited));
        if (id == android.R.id.copy || id == android.R.id.cut) { clip.setPrimaryClip(ClipData.newPlainText("", edited.subSequence(a, b).toString())); if (id == android.R.id.cut) edited.delete(a, b); }
        else if (id == android.R.id.paste) { ClipData d = clip.getPrimaryClip(); if (d == null) return false; edited.replace(a, b, d.getItemAt(0).coerceToText(getContext()).toString()); }
        else if (id == android.R.id.selectAll) Selection.selectAll(edited); else return false;
        sync("menu"); return true;
    }
    private void close() { if (menu != null) { menu.finish(); menu = null; } }
    /** Android gives its own text views this menu. Anything else asks for it, and draws its own handles. */
    private void open() {
        menu = startActionMode(new ActionMode.Callback2() {
            @Override public boolean onCreateActionMode(ActionMode m, Menu to) { to.add(0, android.R.id.cut, 0, android.R.string.cut); to.add(0, android.R.id.copy, 1, android.R.string.copy); to.add(0, android.R.id.paste, 2, android.R.string.paste); to.add(0, android.R.id.selectAll, 3, android.R.string.selectAll); return true; }
            @Override public boolean onPrepareActionMode(ActionMode m, Menu to) { return false; }
            @Override public boolean onActionItemClicked(ActionMode m, MenuItem i) { boolean r = menuAction(i.getItemId()); if (i.getItemId() != android.R.id.selectAll) m.finish(); return r; }
            @Override public void onDestroyActionMode(ActionMode m) { menu = null; }
            @Override public void onGetContentRect(ActionMode m, View v, Rect out) { int[] s = state(); out.set(Math.max(0, s[3] - 80), s[4], s[3] + 1, s[5]); }
        }, ActionMode.TYPE_FLOATING);
    }

    @Override public AccessibilityNodeProvider getAccessibilityNodeProvider() {
        return new AccessibilityNodeProvider() {
            @Override public AccessibilityNodeInfo createAccessibilityNodeInfo(int id) { return node(Host.this, id); }
            @Override public AccessibilityNodeInfo findFocus(int type) { return focused(Host.this, type); }
            @Override public boolean performAction(int id, int action, Bundle a) { return perform(Host.this, id, action, a); }
        };
    }
    @Override public boolean dispatchHoverEvent(MotionEvent e) { return hover(this, e.getAction(), e.getX(), e.getY()) || super.dispatchHoverEvent(e); }
}
