package test.prismata.s03;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.inputmethodservice.InputMethodService;
import android.util.Log;
import android.view.View;
import android.view.inputmethod.InputConnection;

/** A keyboard for the test, in its own process: it does what a broadcast says, over the system's own input channel. */
public final class Keys extends InputMethodService {
    private final BroadcastReceiver told = new BroadcastReceiver() {
        @Override public void onReceive(Context c, Intent i) {
            InputConnection to = getCurrentInputConnection(); String how = i.getStringExtra("do"), t = i.getStringExtra("text");
            if (to == null) { Log.i("s03", "{\"event\":\"keys\",\"what\":\"no connection\"}"); return; }
            if ("compose".equals(how)) for (String step : t.split(",")) to.setComposingText(step, 1);
            else if ("commit".equals(how)) to.commitText(t, 1);
            else if ("finish".equals(how)) to.finishComposingText();
            else if ("delete".equals(how)) to.deleteSurroundingText(i.getIntExtra("n", 1), 0);
            else if ("recompose".equals(how)) to.setComposingRegion(i.getIntExtra("a", 0), i.getIntExtra("b", 0));
            Log.i("s03", "{\"event\":\"keys\",\"what\":\"" + how + "\",\"before\":\"" + to.getTextBeforeCursor(40, 0) + "\",\"after\":\"" + to.getTextAfterCursor(40, 0) + "\"}");
        }
    };
    @Override public void onCreate() { super.onCreate(); registerReceiver(told, new IntentFilter("test.prismata.keys"), Context.RECEIVER_EXPORTED); }
    @Override public void onDestroy() { unregisterReceiver(told); super.onDestroy(); }
    @Override public View onCreateInputView() { View v = new View(this); v.setMinimumHeight(300); v.setBackgroundColor(0xffd6cef8); return v; }
}
