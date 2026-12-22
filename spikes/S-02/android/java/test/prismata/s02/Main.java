package test.prismata.s02;

import android.app.Activity;
import android.os.Bundle;

public final class Main extends Activity {
    static { System.loadLibrary("s02"); }
    @Override protected void onCreate(Bundle state) { super.onCreate(state); setContentView(new Host(this)); }
}
