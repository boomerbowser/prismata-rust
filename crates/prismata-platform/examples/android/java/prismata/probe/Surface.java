package prismata.probe;

import android.app.Activity;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.view.MotionEvent;
import android.view.SurfaceHolder;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import prismata.platform.PrismataView;

/** The library's screen, with words drawn where they stand in place of the renderer. */
final class Surface extends PrismataView implements SurfaceHolder.Callback {
    static { System.loadLibrary("android_probe"); }

    static native void start(Surface view, Activity on, float density, boolean television);
    static native void stop();
    static native void frame(float width, float height);
    static native void touch(long id, int action, float x, float y);
    static native boolean focusOn(int field);
    static native void blur();
    static native String line();
    static native String ink();

    final float density;
    private boolean due;
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);

    Surface(Activity on) {
        super(on);
        density = getResources().getDisplayMetrics().density;
        getHolder().addCallback(this);
        start(this, on, density, on.getPackageManager().hasSystemFeature("android.software.leanback"));
    }

    /** How often a keyboard was given somewhere to type. */
    int made;

    @Override public InputConnection onCreateInputConnection(EditorInfo info) { made++; return super.onCreateInputConnection(info); }

    void soon() {
        if (due) return;
        due = true;
        postOnAnimation(() -> { due = false; now(); });
    }

    void now() {
        if (getWidth() == 0) return;
        frame(getWidth() / density, getHeight() / density);
        paint();
    }

    private void paint() {
        Canvas on = getHolder().getSurface().isValid() ? getHolder().lockCanvas() : null;
        if (on == null) return;
        on.drawColor(Color.WHITE);
        for (String line : ink().split("\n")) {
            String[] part = line.split("\t", 4);
            if (part.length < 4) continue;
            paint.setTextSize(16 * density);
            on.drawText(part[3], Float.parseFloat(part[0]) * density, (Float.parseFloat(part[1]) + 17) * density, paint);
        }
        getHolder().unlockCanvasAndPost(on);
    }

    @Override public void surfaceCreated(SurfaceHolder h) {}
    @Override public void surfaceChanged(SurfaceHolder h, int format, int w, int height) { soon(); }
    @Override public void surfaceDestroyed(SurfaceHolder h) {}

    @Override public boolean onTouchEvent(MotionEvent e) {
        int at = e.getActionIndex();
        for (int i = 0; i < e.getPointerCount(); i++) {
            if (e.getActionMasked() == MotionEvent.ACTION_MOVE || i == at) {
                touch(e.getPointerId(i), e.getActionMasked(), e.getX(i) / density, e.getY(i) / density);
            }
        }
        soon();
        // A finger that rests is told by the time that goes by.
        if (e.getActionMasked() == MotionEvent.ACTION_DOWN) for (int ms = 100; ms <= 700; ms += 100) postDelayed(this::soon, ms);
        return true;
    }
}
