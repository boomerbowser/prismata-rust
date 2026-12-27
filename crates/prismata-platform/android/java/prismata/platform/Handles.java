package prismata.platform;

import android.content.res.TypedArray;
import android.graphics.Canvas;
import android.graphics.Rect;
import android.graphics.drawable.Drawable;
import android.os.Build;
import android.view.ActionMode;
import android.view.Gravity;
import android.view.Menu;
import android.view.MenuItem;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowManager;
import android.widget.Magnifier;
import android.widget.PopupWindow;

/**
 * The handles, the magnifier and the small menu that Android's own text views
 * have around what a finger selects. They are the system's own pictures, its own
 * magnifier and its own menu: Android gives them to other views piece by piece,
 * and this puts them where the words are.
 */
final class Handles {
    private static final int NONE = 0, CARET = 1, SELECTION = 2;
    /** How long the handle under a caret stays, as in Android's own. */
    private static final int STAYS = 4000;

    private final PrismataView view;
    private final Handle middle, left, right;
    private int shows = NONE;
    /** A finger chose what is selected, and not a key. */
    private boolean touched;
    private ActionMode menu;
    private Magnifier magnifier;
    private final Runnable goes = this::gone;

    Handles(PrismataView view) {
        this.view = view;
        middle = new Handle(android.R.attr.textSelectHandle, 0.5f);
        left = new Handle(android.R.attr.textSelectHandleLeft, 0.75f);
        right = new Handle(android.R.attr.textSelectHandleRight, 0.25f);
    }

    /** A finger touched the field and came up. */
    void tapped() { touched = true; shows = CARET; arrange(false); }

    /** A finger rests on the field, which selects the word there, or asks for the menu. */
    void held() { touched = true; shows = CARET; arrange(true); }

    /** The words, or what is selected of them, are elsewhere. */
    void follow() { if (touched) arrange(menu != null); }

    void gone() {
        touched = false;
        shows = NONE;
        view.removeCallbacks(goes);
        middle.hide();
        left.hide();
        right.hide();
        close();
    }

    private void close() {
        ActionMode was = menu;
        menu = null;
        if (was != null) was.finish();
    }

    private boolean dragged() { return middle.dragged || left.dragged || right.dragged; }

    private void arrange(boolean asks) {
        long[] now = PrismataView.standing(view.bridge());
        if (now == null) { gone(); return; }
        int from = (int) now[PrismataView.FROM], to = (int) now[PrismataView.TO];
        shows = from != to ? SELECTION : shows == SELECTION ? CARET : shows;
        view.removeCallbacks(goes);
        if (shows == SELECTION) {
            float[] a = PrismataView.caret(view.bridge(), from), b = PrismataView.caret(view.bridge(), to);
            // Of words read from the right the first is on the right.
            boolean turned = a != null && b != null && a[1] == b[1] && a[0] > b[0];
            middle.hide();
            left.put(turned ? to : from);
            right.put(turned ? from : to);
            if (!dragged()) open();
        } else {
            left.hide();
            right.hide();
            // Under a caret in an empty field there is nothing to drag along.
            if (now[PrismataView.LENGTH] > 0) middle.put(from); else middle.hide();
            if (asks && !dragged()) open(); else if (!dragged()) close();
            if (!dragged() && menu == null) view.postDelayed(goes, STAYS);
        }
    }

    // ---------------------------------------------------------------- the menu

    private boolean has(int id) {
        long[] now = PrismataView.standing(view.bridge());
        int[] entry = PrismataView.entry(view.bridge());
        if (now == null || entry == null) return false;
        boolean some = now[PrismataView.FROM] != now[PrismataView.TO], reads = entry[2] != 0, secret = entry[3] != 0;
        if (id == android.R.id.copy) return some && !secret;
        if (id == android.R.id.cut) return some && !secret && !reads;
        if (id == android.R.id.paste) return !reads && Board.has(view.getContext());
        return now[PrismataView.TO] - now[PrismataView.FROM] < now[PrismataView.LENGTH];
    }

    private void open() {
        if (menu != null) { menu.invalidate(); menu.invalidateContentRect(); return; }
        menu = view.startActionMode(new ActionMode.Callback2() {
            @Override public boolean onCreateActionMode(ActionMode mode, Menu to) {
                to.add(0, android.R.id.cut, 0, android.R.string.cut);
                to.add(0, android.R.id.copy, 1, android.R.string.copy);
                to.add(0, android.R.id.paste, 2, android.R.string.paste);
                to.add(0, android.R.id.selectAll, 3, android.R.string.selectAll);
                return onPrepareActionMode(mode, to);
            }
            @Override public boolean onPrepareActionMode(ActionMode mode, Menu to) {
                for (int i = 0; i < to.size(); i++) to.getItem(i).setVisible(has(to.getItem(i).getItemId()));
                return to.hasVisibleItems();
            }
            @Override public boolean onActionItemClicked(ActionMode mode, MenuItem item) {
                PrismataView.act(view.bridge(), PrismataView.what(item.getItemId()));
                view.settle();
                if (item.getItemId() == android.R.id.selectAll) arrange(true); else gone();
                return true;
            }
            @Override public void onDestroyActionMode(ActionMode mode) { if (menu == mode) menu = null; }
            @Override public void onGetContentRect(ActionMode mode, View on, Rect out) {
                long[] now = PrismataView.standing(view.bridge());
                if (now == null) return;
                float[] a = PrismataView.caret(view.bridge(), (int) now[PrismataView.FROM]), b = PrismataView.caret(view.bridge(), (int) now[PrismataView.TO]);
                if (a == null || b == null) return;
                float x = Math.min(a[0], b[0]), end = Math.max(a[0], b[0]) + 1;
                // The handles hang below, and the menu is not to lie on them.
                out.set((int) x, (int) Math.min(a[1], b[1]), (int) end, (int) Math.max(a[2], b[2]) + left.getHeight());
            }
        }, ActionMode.TYPE_FLOATING);
    }

    // ------------------------------------------------------------- the handles

    private final class Handle extends View {
        private final Drawable picture;
        /** Which part of the way across it the point is. */
        private final float point;
        private final PopupWindow window;
        private int at;
        private boolean dragged;
        private float fromX, fromY;

        Handle(int which, float point) {
            super(view.getContext());
            TypedArray own = view.getContext().obtainStyledAttributes(new int[] {which});
            picture = own.getDrawable(0);
            own.recycle();
            this.point = point;
            window = new PopupWindow(this, wide(), tall());
            window.setClippingEnabled(false);
            window.setSplitTouchEnabled(true);
            window.setAnimationStyle(0);
            window.setWindowLayoutType(WindowManager.LayoutParams.TYPE_APPLICATION_SUB_PANEL);
            // The keyboard stays, and what is under the handle does not hear it.
            window.setInputMethodMode(PopupWindow.INPUT_METHOD_NOT_NEEDED);
            setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
        }

        private int least() { return (int) (48 * view.density()); }
        private int wide() { return Math.max(picture == null ? 0 : picture.getIntrinsicWidth(), least()); }
        private int tall() { return Math.max(picture == null ? 0 : picture.getIntrinsicHeight(), least()); }
        /** Where in the window the point is that stands at the words. */
        private float hot() { return picture == null ? 0 : (wide() - picture.getIntrinsicWidth()) / 2f + picture.getIntrinsicWidth() * point; }

        @Override protected void onMeasure(int w, int h) { setMeasuredDimension(wide(), tall()); }
        @Override protected void onDraw(Canvas on) {
            int from = (wide() - picture.getIntrinsicWidth()) / 2;
            picture.setBounds(from, 0, from + picture.getIntrinsicWidth(), picture.getIntrinsicHeight());
            picture.draw(on);
        }

        void put(int at) {
            this.at = at;
            float[] caret = PrismataView.caret(view.bridge(), at), field = PrismataView.field(view.bridge());
            boolean seen = picture != null && caret != null && field != null
                && caret[0] >= field[0] - 1 && caret[0] <= field[2] + 1 && caret[2] > 0 && caret[2] <= view.getHeight() + 1;
            // One that a finger holds stays under it.
            if (!seen && !dragged) { hide(); return; }
            if (caret == null) return;
            int[] in = new int[2];
            view.getLocationInWindow(in);
            int x = Math.round(in[0] + caret[0] - hot()), y = Math.round(in[1] + caret[2]);
            if (window.isShowing()) window.update(x, y, -1, -1); else window.showAtLocation(view, Gravity.NO_GRAVITY, x, y);
        }

        void hide() { dragged = false; if (window.isShowing()) window.dismiss(); }

        @Override public boolean onTouchEvent(MotionEvent e) {
            int[] on = new int[2];
            view.getLocationOnScreen(on);
            float x = e.getRawX() - on[0], y = e.getRawY() - on[1];
            float[] caret = PrismataView.caret(view.bridge(), at);
            if (caret == null) { hide(); return true; }
            switch (e.getActionMasked()) {
                case MotionEvent.ACTION_DOWN:
                    dragged = true;
                    // The finger is below the line, and the words follow as if it were on it.
                    fromX = caret[0] - x;
                    fromY = (caret[1] + caret[2]) / 2 - y;
                    view.removeCallbacks(goes);
                    if (this != middle) close();
                    return true;
                case MotionEvent.ACTION_MOVE:
                    drag(x + fromX, y + fromY);
                    return true;
                case MotionEvent.ACTION_UP:
                case MotionEvent.ACTION_CANCEL:
                    dragged = false;
                    if (Build.VERSION.SDK_INT >= 28 && magnifier != null) magnifier.dismiss();
                    // One that was only touched asks for the menu, or puts it away.
                    boolean moved = Math.abs(x + fromX - caret[0]) > caret[2] - caret[1];
                    arrange(this != middle || !moved && menu == null);
                    return true;
                default:
                    return true;
            }
        }

        private void drag(float x, float y) {
            long[] now = PrismataView.standing(view.bridge());
            int to = PrismataView.nearest(view.bridge(), x, y);
            if (now == null || to < 0) return;
            if (this == middle) {
                if (to != at) PrismataView.select(view.bridge(), to, to);
            } else {
                int from = (int) now[PrismataView.FROM], end = (int) now[PrismataView.TO], other = at == from ? end : from;
                // They meet and do not pass: one letter at least stays selected.
                if (to == other || (to < other) != (at < other)) return;
                PrismataView.select(view.bridge(), other, to);
            }
            if (to != at) view.settle();
            arrange(false);
            if (Build.VERSION.SDK_INT >= 28) {
                if (magnifier == null) magnifier = new Magnifier(view);
                float[] caret = PrismataView.caret(view.bridge(), at);
                if (caret != null) magnifier.show(Math.max(0, Math.min(view.getWidth(), x)), (caret[1] + caret[2]) / 2);
            }
        }
    }
}
