package prismata.probe;

import android.app.Activity;
import android.content.Intent;
import android.graphics.Insets;
import android.os.Bundle;
import android.util.Log;
import android.view.WindowInsets;
import android.widget.FrameLayout;

/** Shows the library's screen. With `--es script all` it checks it, too. */
public final class Screen extends Activity {
    Surface surface;

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        surface = new Surface(this);
        FrameLayout all = new FrameLayout(this);
        all.addView(surface);
        all.setOnApplyWindowInsetsListener((v, i) -> {
            Insets bars = i.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
            all.setPadding(bars.left, bars.top, bars.right, bars.bottom);
            return i;
        });
        setContentView(all);
        run(getIntent());
    }

    @Override protected void onNewIntent(Intent intent) { super.onNewIntent(intent); run(intent); }

    private void run(Intent intent) {
        String which = intent.getStringExtra("script");
        if (which == null) return;
        surface.postDelayed(() -> {
            try {
                new Script(this).run(which);
            } catch (Throwable e) {
                Log.i("prismata", "failed " + Log.getStackTraceString(e).replace('\n', ' '));
            }
        }, 1500);
    }

    @Override protected void onDestroy() { Surface.stop(); super.onDestroy(); }
}
