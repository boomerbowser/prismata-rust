package prismata.shell;

import android.content.res.Configuration;
import android.os.Handler;
import android.os.Looper;
import android.view.Choreographer;
import android.view.InputDevice;
import android.view.MotionEvent;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.ViewConfiguration;
import prismata.platform.PrismataView;
import prismata.platform.Services;

/**
 * The view of one window. It hands on what a finger does, and asks Rust for a
 * frame when the display is ready for one. It decides nothing. Used on the main
 * thread, but for {@link #wake}.
 */
final class Stage extends PrismataView implements SurfaceHolder.Callback, Choreographer.FrameCallback {
    private static final Handler MAIN = new Handler(Looper.getMainLooper());

    private final PrismataActivity activity;
    /** Which window is this one's. None is 0. */
    private long window;
    private boolean due, seen;
    private final Runnable later = this::soon;

    /** Whether no window waits for an activity, and it is not `window` that comes back. */
    static native boolean needs(long window);
    private static native long begin(Stage view, PrismataActivity on, Services services, long window, boolean television, int narrowest);
    /** Whether the window is over, or only this activity of it. */
    private static native void leave(long window, boolean ends);
    private static native void seen(long window, boolean seen);
    private static native void surface(long window, Surface surface);
    /** What there is to do next: nothing where it is less than 0, a frame at 0, or a look after so many milliseconds. */
    private static native long frame(long window, float width, float height, float density);
    private static native void pointer(long window, int id, int tool, int action, int button, float x, float y, float pressure, int meta);
    private static native void wheel(long window, float x, float y, float byX, float byY);
    private static native void away(long window);
    private static native void back(long window);
    private static native void spare(long window);
    private static native boolean goesBack(long window);
    private static native void woken();

    Stage(PrismataActivity activity) {
        super(activity);
        this.activity = activity;
        getHolder().addCallback(this);
    }

    /** Called from any thread. */
    static void wake() { MAIN.post(Stage::woken); }

    boolean begin(long was) {
        Configuration now = getResources().getConfiguration();
        boolean television = (now.uiMode & Configuration.UI_MODE_TYPE_MASK) == Configuration.UI_MODE_TYPE_TELEVISION;
        window = begin(this, activity, new Services(activity), was, television, now.smallestScreenWidthDp);
        return window != 0;
    }

    long which() { return window; }

    void leave(boolean ends) {
        seen = false;
        rest();
        leave(window, ends);
        window = 0;
    }

    void seen(boolean seen) {
        this.seen = seen;
        seen(window, seen);
        if (seen) soon(); else rest();
    }

    void away() { away(window); soon(); }
    void back() { back(window); soon(); }
    void spare() { spare(window); }

    private void rest() {
        due = false;
        Choreographer.getInstance().removeFrameCallback(this);
        removeCallbacks(later);
    }

    /** Something happened, and there may be a frame to draw. */
    void soon() {
        if (due || !seen || window == 0) return;
        due = true;
        Choreographer.getInstance().postFrameCallback(this);
    }

    @Override public void doFrame(long at) {
        rest();
        float density = getResources().getDisplayMetrics().density;
        long next = frame(window, getWidth() / density, getHeight() / density, density);
        activity.goesBack(goesBack(window));
        if (next == 0) soon(); else if (next > 0) postDelayed(later, next);
    }

    void another() { activity.another(); }
    void end() { activity.finishAndRemoveTask(); }

    @Override public void surfaceCreated(SurfaceHolder h) { surface(window, h.getSurface()); soon(); }
    @Override public void surfaceChanged(SurfaceHolder h, int format, int w, int height) { soon(); }
    /** Nothing may draw on it after this returns. */
    @Override public void surfaceDestroyed(SurfaceHolder h) { surface(window, null); }

    private void tell(MotionEvent e, int i, int action) {
        float density = getResources().getDisplayMetrics().density;
        int button = e.getActionButton() != 0 ? e.getActionButton() : e.getButtonState();
        pointer(window, e.getPointerId(i), e.getToolType(i), action, button, e.getX(i) / density, e.getY(i) / density, e.getPressure(i), e.getMetaState());
    }

    @Override public boolean onTouchEvent(MotionEvent e) {
        int action = e.getActionMasked();
        for (int i = 0; i < e.getPointerCount(); i++) {
            if (action == MotionEvent.ACTION_MOVE || action == MotionEvent.ACTION_CANCEL || i == e.getActionIndex()) tell(e, i, action);
        }
        soon();
        return true;
    }

    @Override public boolean onHoverEvent(MotionEvent e) {
        tell(e, 0, e.getActionMasked());
        soon();
        return true;
    }

    @Override public boolean onGenericMotionEvent(MotionEvent e) {
        if (e.getActionMasked() != MotionEvent.ACTION_SCROLL || !e.isFromSource(InputDevice.SOURCE_CLASS_POINTER)) return super.onGenericMotionEvent(e);
        float density = getResources().getDisplayMetrics().density;
        ViewConfiguration as = ViewConfiguration.get(getContext());
        wheel(window, e.getX() / density, e.getY() / density,
            e.getAxisValue(MotionEvent.AXIS_HSCROLL) * as.getScaledHorizontalScrollFactor() / density,
            -e.getAxisValue(MotionEvent.AXIS_VSCROLL) * as.getScaledVerticalScrollFactor() / density);
        soon();
        return true;
    }
}
