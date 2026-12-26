package prismata.probe;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;
import android.os.Handler;
import android.util.Log;
import prismata.platform.Services;

/** The activity of the probe. See examples/android.rs. */
public final class Probe extends Activity {
    static { System.loadLibrary("android_probe"); }

    static native void start(Services services);
    static native void play(int which);
    static native void open(String panel, String folder);
    static native void stop();

    static void say(String text) { Log.i("prismata", text); }

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        start(new Services(this));
    }

    @Override protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        if (intent.hasExtra("play")) next(0);
        if (intent.hasExtra("open")) open(intent.getStringExtra("open"), getFilesDir().getPath());
        if (intent.hasExtra("stop")) { stop(); say("stopped"); }
    }

    private void next(int which) {
        play(which);
        if (which < 16) new Handler(getMainLooper()).postDelayed(() -> next(which + 1), 700);
    }

    @Override protected void onDestroy() { stop(); super.onDestroy(); }
}
