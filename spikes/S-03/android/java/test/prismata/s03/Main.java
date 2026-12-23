package test.prismata.s03;

import android.app.Activity;
import android.os.Bundle;

public final class Main extends Activity {
    static { System.loadLibrary("s03"); }
    @Override protected void onCreate(Bundle state) { super.onCreate(state); setContentView(new Host(this)); }
}
