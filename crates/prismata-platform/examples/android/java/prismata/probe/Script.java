package prismata.probe;

import android.content.ClipDescription;
import android.content.ClipboardManager;
import android.graphics.Rect;
import android.os.Bundle;
import android.text.InputType;
import android.util.Log;
import android.view.KeyEvent;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityNodeInfo.AccessibilityAction;
import android.view.accessibility.AccessibilityNodeProvider;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.ExtractedTextRequest;
import android.view.inputmethod.InputConnection;
import java.util.ArrayList;
import java.util.List;

/** Asks of the screen what a keyboard and TalkBack would ask, and fails loudly. */
final class Script {
    private final Screen on;
    private final Surface view;
    private InputConnection typist;
    private EditorInfo info;

    Script(Screen on) { this.on = on; this.view = on.surface; }

    static void say(String words) { Log.i("prismata", words); }

    static void is(Object now, Object wanted) {
        if (!String.valueOf(now).equals(String.valueOf(wanted))) throw new AssertionError("<" + now + "> is not <" + wanted + ">");
    }
    static void has(String all, String part) { if (!all.contains(part)) throw new AssertionError("no <" + part + "> in <" + all + ">"); }
    static void yes(boolean yes, String what) { if (!yes) throw new AssertionError(what); }

    void run(String which) {
        if (which.equals("speak")) { speak(); return; }
        boolean television = on.getPackageManager().hasSystemFeature("android.software.leanback");
        typing(); say("ok typing");
        composing(); say("ok composing");
        keyboards(); say("ok keyboards");
        clipboard(); say("ok clipboard");
        keys(television); say("ok keys");
        reading(); say("ok reading");
        say("script done");
    }

    private void type(int field) {
        Surface.focusOn(field);
        view.now();
        info = new EditorInfo();
        typist = view.onCreateInputConnection(info);
        yes(typist != null, "a field takes a keyboard");
    }
    private String before() { return typist.getTextBeforeCursor(100, 0).toString(); }
    private String after() { return typist.getTextAfterCursor(100, 0).toString(); }
    private void empty() {
        typist.performContextMenuAction(android.R.id.selectAll);
        typist.commitText("", 1);
        view.now();
        is(before() + after(), "");
    }

    private void typing() {
        Surface.blur();
        view.now();
        yes(!view.onCheckIsTextEditor() && view.onCreateInputConnection(new EditorInfo()) == null, "a keyboard with no field");
        type(0);
        yes(view.onCheckIsTextEditor(), "not a text editor");
        // Android's own answer at the start of a line is "words", whatever is asked.
        yes(typist.getCursorCapsMode(InputType.TYPE_TEXT_FLAG_CAP_SENTENCES) != 0, "a sentence begins small");
        // A word that is corrected as it is finished.
        typist.setComposingText("Teh", 1);
        is(before(), "Teh");
        typist.beginBatchEdit();
        typist.commitText("The", 1);
        typist.commitText(" ", 1);
        typist.endBatchEdit();
        is(before(), "The ");
        is(typist.getCursorCapsMode(InputType.TYPE_TEXT_FLAG_CAP_SENTENCES), 0);
        typist.commitText("end", 1);
        has(Surface.line(), "name=\"The end\"");
        // The caret beside what was put in, before it and after it.
        typist.setSelection(4, 7);
        is(typist.getSelectedText(0), "end");
        typist.commitText("tea", 0);
        is(before() + "|" + after(), "The |tea");
        typist.commitText("a", -1);
        is(before() + "|" + after(), "The| atea");
        typist.setSelection(4, 5);
        typist.commitText("", 1);
        typist.commitText("x", 3);
        is(before() + "|" + after(), "The xte|a");
        // Past the end is nowhere.
        typist.setSelection(0, 99);
        is(before() + "|" + after(), "The xte|a");
        typist.deleteSurroundingText(3, 1);
        is(before() + "|" + after(), "The |");
        // Letters of two units.
        typist.commitText("a😀b😀", 1);
        typist.deleteSurroundingTextInCodePoints(3, 0);
        is(before(), "The a");
        typist.commitText("😀", 1);
        is(typist.getTextBeforeCursor(1, 0), "");
        is(typist.getTextBeforeCursor(2, 0), "😀");
        is(typist.getExtractedText(new ExtractedTextRequest(), 0).text, "The a😀");
        if (android.os.Build.VERSION.SDK_INT >= 31) {
            typist.setSelection(2, 4);
            var around = typist.getSurroundingText(1, 3, 0);
            is(around.getText() + " " + around.getSelectionStart() + " " + around.getSelectionEnd() + " " + around.getOffset(), "he a😀 1 3 1");
        }
        empty();
        // What was a field's connection does nothing to the next one.
        InputConnection old = typist;
        old.commitText("Milk", 1);
        type(2);
        yes(!old.commitText("wrong", 1), "a connection outlived its field");
        old.closeConnection();
        has(Surface.line(), "name=\"Milk\" notes=\"\"");
        typist.commitText("one", 1);
        typist.performEditorAction(EditorInfo.IME_ACTION_NONE);
        typist.commitText("two", 1);
        has(Surface.line(), "notes=\"one\\ntwo\"");
        empty();
        type(0);
        empty();
    }

    private void composing() {
        type(0);
        typist.setComposingText("に", 1);
        typist.setComposingText("にほん", 1);
        is(before(), "にほん");
        typist.setComposingText("日本", 1);
        typist.commitText("日本", 1);
        typist.commitText("語", 1);
        has(Surface.line(), "name=\"日本語\"");
        // The words before the caret are gone back to, and are others.
        typist.setComposingRegion(2, 0);
        typist.setComposingText("英", 1);
        typist.finishComposingText();
        is(before() + "|" + after(), "英|語");
        // What is composed is no part of what is erased around it.
        typist.setSelection(1, 1);
        typist.setComposingText("xx", 1);
        typist.deleteSurroundingText(1, 1);
        is(before() + "|" + after(), "xx|");
        // Nothing at all takes it back.
        typist.setComposingText("", 1);
        is(before() + after(), "");
        typist.setComposingText("نعناع", 1);
        typist.finishComposingText();
        has(Surface.line(), "name=\"نعناع\"");
        empty();
    }

    private void keyboards() {
        type(0);
        is(info.inputType, InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES | InputType.TYPE_TEXT_FLAG_AUTO_CORRECT);
        is(info.imeOptions & EditorInfo.IME_MASK_ACTION, EditorInfo.IME_ACTION_DONE);
        // Told of its own typing a keyboard begins again, and loses its place.
        yes(view.hasWindowFocus() && view.isFocused(), "no keyboard would come here");
        int made = view.made;
        for (String letter : "Rice".split("")) { typist.commitText(letter, 1); view.now(); }
        press(KeyEvent.KEYCODE_S, 0);
        is(view.made, made);
        // What the application changes it cannot know.
        does("Add", AccessibilityNodeInfo.ACTION_CLICK, null);
        yes(view.made > made, "the keyboard has words that are gone");
        is(before(), "");
        does("Rices", AccessibilityNodeInfo.ACTION_CLICK, null);
        does("Remove", AccessibilityNodeInfo.ACTION_CLICK, null);
        does("Take off", AccessibilityNodeInfo.ACTION_CLICK, null);
        yes(!there("Rices"), "it is still there");
        does("Bread", AccessibilityNodeInfo.ACTION_CLICK, null);
        type(1);
        is(info.inputType, InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD);
        yes((info.imeOptions & EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING) != 0, "a password is learnt from");
        typist.commitText("cat", 1);
        is(before(), "•••");
        is(typist.getExtractedText(new ExtractedTextRequest(), 0).text, "•••");
        has(Surface.line(), "secret=\"***\"");
        type(2);
        yes((info.inputType & InputType.TYPE_TEXT_FLAG_MULTI_LINE) != 0, "one line");
        yes((info.imeOptions & EditorInfo.IME_FLAG_NO_ENTER_ACTION) != 0, "the return key does not end the line");
    }

    private void clipboard() {
        ClipboardManager board = on.getSystemService(ClipboardManager.class);
        type(1);
        typist.performContextMenuAction(android.R.id.selectAll);
        board.clearPrimaryClip();
        typist.performContextMenuAction(android.R.id.copy);
        yes(!board.hasPrimaryClip(), "a password was copied");
        type(0);
        typist.commitText("Sugar", 1);
        typist.performContextMenuAction(android.R.id.selectAll);
        typist.performContextMenuAction(android.R.id.cut);
        has(Surface.line(), "name=\"\"");
        yes(board.getPrimaryClipDescription().hasMimeType(ClipDescription.MIMETYPE_TEXT_PLAIN), "nothing was cut");
        typist.performContextMenuAction(android.R.id.paste);
        typist.performContextMenuAction(android.R.id.paste);
        has(Surface.line(), "name=\"SugarSugar\"");
        typist.performContextMenuAction(android.R.id.undo);
        has(Surface.line(), "name=\"Sugar\"");
        typist.performContextMenuAction(android.R.id.redo);
        has(Surface.line(), "name=\"SugarSugar\"");
        empty();
    }

    private void press(int code, int meta) {
        long now = android.os.SystemClock.uptimeMillis();
        int source = android.view.InputDevice.SOURCE_KEYBOARD;
        for (int action : new int[] {KeyEvent.ACTION_DOWN, KeyEvent.ACTION_UP}) {
            view.dispatchKeyEvent(new KeyEvent(now, now, action, code, 0, meta, android.view.KeyCharacterMap.VIRTUAL_KEYBOARD, 0, 0, source));
        }
        view.now();
    }

    private void keys(boolean television) {
        type(0);
        press(KeyEvent.KEYCODE_A, KeyEvent.META_SHIFT_ON | KeyEvent.META_SHIFT_LEFT_ON);
        press(KeyEvent.KEYCODE_B, 0);
        press(KeyEvent.KEYCODE_SPACE, 0);
        press(KeyEvent.KEYCODE_C, 0);
        has(Surface.line(), "name=\"Ab c\"");
        press(KeyEvent.KEYCODE_DEL, 0);
        is(before(), "Ab ");
        press(KeyEvent.KEYCODE_A, KeyEvent.META_CTRL_ON | KeyEvent.META_CTRL_LEFT_ON);
        is(typist.getSelectedText(0), "Ab ");
        press(KeyEvent.KEYCODE_FORWARD_DEL, 0);
        is(before() + after(), "");
        // What is around the field hears a key before it does.
        if (!television) { press(KeyEvent.KEYCODE_DPAD_DOWN, 0); has(Surface.line(), "downs=1"); }
        yes(view.onCheckIsTextEditor(), "the focus went");
    }

    // ------------------------------------------------------------ read aloud

    private static final class Seen { int id; AccessibilityNodeInfo node; }

    /**
     * Everything there is. Android keeps the numbers of a node's children to
     * itself, and the adapter gives them out one after the other as it is asked.
     */
    private List<Seen> seen() {
        AccessibilityNodeProvider reader = view.getAccessibilityNodeProvider();
        List<Seen> all = new ArrayList<>();
        AccessibilityNodeInfo root = reader.createAccessibilityNodeInfo(-1);
        yes(root != null && root.getChildCount() > 0, "nothing is read");
        for (int id = 0; id < 400; id++) {
            AccessibilityNodeInfo node = reader.createAccessibilityNodeInfo(id);
            if (node == null) continue;
            Seen s = new Seen();
            s.id = id; s.node = node;
            all.add(s);
        }
        return all;
    }

    private static String name(AccessibilityNodeInfo n) {
        CharSequence name = n.isEditable() || n.isPassword() ? n.getHintText() : n.getContentDescription();
        if (name == null) name = n.getText();
        return name == null ? "" : name.toString();
    }

    private Seen find(String name) {
        view.now();
        for (Seen s : seen()) if (name(s.node).equals(name)) return s;
        throw new AssertionError("no " + name);
    }
    private boolean there(String name) {
        for (Seen s : seen()) if (name(s.node).equals(name)) return true;
        return false;
    }

    private boolean does(String name, int action, Bundle with) {
        boolean did = view.getAccessibilityNodeProvider().performAction(find(name).id, action, with);
        view.now();
        return did;
    }

    private static AccessibilityAction act(AccessibilityNodeInfo of, String name) {
        for (AccessibilityAction a : of.getActionList()) if (name.contentEquals(String.valueOf(a.getLabel()))) return a;
        throw new AssertionError("no act " + name);
    }

    private void reading() {
        AccessibilityNodeProvider reader = view.getAccessibilityNodeProvider();
        Surface.blur();
        view.now();
        seen();
        view.now();
        for (Seen s : seen()) {
            Rect at = new Rect();
            s.node.getBoundsInScreen(at);
            say("node " + s.node.getClassName() + " <" + name(s.node) + "> text=" + s.node.getText() + " at " + at.toShortString());
        }
        yes(find("Shopping list").node.isHeading(), "not a heading");
        yes(!find("Bread").node.isHeading(), "a heading");
        AccessibilityNodeInfo items = find("Items").node;
        is(items.getCollectionInfo().getRowCount(), 3);
        is(find("Bread").node.getCollectionItemInfo().getRowIndex(), 0);
        is(find("نعناع").node.getCollectionItemInfo().getRowIndex(), 1);
        yes(find("Bread").node.isSelected() && !find("نعناع").node.isSelected(), "the wrong one is chosen");
        // A field is as one of Android's own.
        AccessibilityNodeInfo name = find("Item name").node;
        yes(name.isEditable() && name.isShowingHintText() && name.getContentDescription() == null, "a field with no words");
        Bundle words = new Bundle();
        words.putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, "Tea");
        yes(does("Item name", AccessibilityNodeInfo.ACTION_SET_TEXT, words), "words are not set");
        has(Surface.line(), "name=\"Tea\"");
        name = find("Item name").node;
        is(name.getText(), "Tea");
        yes(!name.isShowingHintText(), "its words are taken for a hint");
        // Of a password there are dots and nothing else.
        AccessibilityNodeInfo secret = find("Password").node;
        yes(secret.isPassword() && !secret.isShowingHintText(), "not a password");
        is(secret.getText(), "•••");
        // The focus, and what is asked of what has it.
        yes(does("Item name", AccessibilityNodeInfo.ACTION_FOCUS, null), "no focus");
        is(name(reader.findFocus(AccessibilityNodeInfo.FOCUS_INPUT)), "Item name");
        words = new Bundle();
        words.putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_START_INT, 1);
        words.putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_END_INT, 3);
        yes(does("Item name", AccessibilityNodeInfo.ACTION_SET_SELECTION, words), "not selected");
        type(0);
        is(typist.getSelectedText(0), "ea");
        yes(does("Item name", AccessibilityNodeInfo.ACTION_CUT, null), "not cut");
        has(Surface.line(), "name=\"T\"");
        yes(does("Bread", AccessibilityNodeInfo.ACTION_ACCESSIBILITY_FOCUS, null), "not read");
        is(name(reader.findFocus(AccessibilityNodeInfo.FOCUS_ACCESSIBILITY)), "Bread");
        // What a swipe would do, by its name; and a dialog is all there is.
        AccessibilityAction remove = act(find("Bread").node, "Remove");
        yes(does("Bread", remove.getId(), null), "not removed");
        yes(there("Keep") && !there("Add"), "what is beneath a dialog is read");
        is(find("Remove this item?").node.getPaneTitle(), "Remove this item?");
        yes(does("Keep", AccessibilityNodeInfo.ACTION_CLICK, null), "not kept");
        yes(there("Add") && !there("Keep"), "the dialog stayed");
        yes(!does("Add", remove.getId(), null), "it did what it cannot");
    }

    // ---------------------------------------------------------------- spoken

    private int after;

    private void later(String what, Runnable does) {
        view.postDelayed(() -> { say("step " + what); does.run(); view.now(); }, after);
        after += 2500;
    }

    private void go(String name) {
        later(name, () -> view.getAccessibilityNodeProvider().performAction(find(name).id, AccessibilityNodeInfo.ACTION_ACCESSIBILITY_FOCUS, null));
    }

    /** Goes through the screen as a person with TalkBack does, a while at each. `Voice` writes down what is said. */
    private void speak() {
        Surface.blur();
        view.now();
        seen();
        for (String name : new String[] {"Shopping list", "Item name", "Add", "Bread", "نعناع", "お茶", "3 items", "Password", "Notes"}) go(name);
        later("a field with the focus", () -> does("Item name", AccessibilityNodeInfo.ACTION_CLICK, null));
        later("typing", () -> { type(0); typist.commitText("Tea", 1); });
        go("Add");
        go("Item name");
        go("Add");
        later("press Add", () -> does("Add", AccessibilityNodeInfo.ACTION_CLICK, null));
        go("Bread");
        later("Remove, by its name", () -> does("Bread", act(find("Bread").node, "Remove").getId(), null));
        go("Keep");
        later("press Keep", () -> does("Keep", AccessibilityNodeInfo.ACTION_CLICK, null));
        later("done", () -> say("script done"));
    }
}
