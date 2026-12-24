package test.prismata.scroll;

import android.app.Activity;
import android.graphics.*;
import android.os.Bundle;
import android.util.Log;
import android.view.*;
import android.widget.*;

/** Spike S-09, scrolling on Android: the system's fling and its stretch, written down frame by frame for
 *  fit_android.py. Throwaway. Extras: mode = fling | hold | release | absorb, and value (velocity, or pull in 1/1000). */
public final class Main extends Activity {
    static void say(String s) { Log.i("S09", s); }

    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        setContentView(new Page());
    }

    final class Page extends View {
        final EdgeEffect edge = new EdgeEffect(Main.this);
        final OverScroller fling = new OverScroller(Main.this);
        final String mode = getIntent().getStringExtra("mode");
        final float value = getIntent().getIntExtra("value", 0);
        final Paint ink = new Paint();
        int frame; long last;

        Page() { super(Main.this); }

        @Override protected void onDraw(Canvas c) {
            long t = android.view.animation.AnimationUtils.currentAnimationTimeMillis();
            c.drawColor(Color.WHITE);
            for (int y = 0; y < getHeight(); y += 100) { ink.setColor(Color.BLACK); c.drawRect(getWidth() / 4f, y, getWidth() / 2f, y + 10, ink); }
            if (frame == 0) {
                edge.setSize(getWidth(), getHeight());
                ViewConfiguration v = ViewConfiguration.get(Main.this);
                say("start width=" + getWidth() + " height=" + getHeight() + " density=" + getResources().getDisplayMetrics().density + " friction=" + ViewConfiguration.getScrollFriction()
                    + " min=" + v.getScaledMinimumFlingVelocity() + " max=" + v.getScaledMaximumFlingVelocity() + " mode=" + mode + " value=" + value);
            }
            if (frame == 30) {
                if (mode.equals("fling")) { fling.fling(0, 0, 0, (int) value, 0, 0, 0, 1 << 28); say("go t=" + t + " final=" + fling.getFinalY()); }
                if (mode.equals("absorb")) { edge.onAbsorb((int) value); say("go t=" + t); }
                if (mode.equals("hold") || mode.equals("release")) { edge.onPullDistance(value / 1000f, 0.5f); say("held distance=" + edge.getDistance()); }
            }
            if (frame == 60 && mode.equals("release")) { edge.onRelease(); say("go t=" + t + " distance=" + edge.getDistance()); }
            if (frame > 30 && mode.equals("fling")) {
                boolean more = fling.computeScrollOffset();
                say("t=" + t + " y=" + fling.getCurrY() + " v=" + fling.getCurrVelocity());
                if (!more) { say("still"); return; }
            } else if (frame > 30) {
                if (!mode.equals("hold")) say("t=" + t + " d=" + edge.getDistance());
                boolean more = edge.draw(c);
                if (frame > 60 && !more && !mode.equals("hold")) { say("still"); return; }
            }
            frame++; postInvalidateOnAnimation();
        }
    }
}
