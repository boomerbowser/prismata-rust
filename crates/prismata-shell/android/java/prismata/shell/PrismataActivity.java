package prismata.shell;

import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Insets;
import android.os.Build;
import android.os.Bundle;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.widget.FrameLayout;
import android.window.OnBackInvokedCallback;
import android.window.OnBackInvokedDispatcher;

/**
 * One window of an application written with Prismata alone. An application names
 * this class in its manifest, and its own library beside it:
 * <pre>
 * &lt;activity android:name="prismata.shell.PrismataActivity" android:exported="true"&gt;
 *     &lt;meta-data android:name="prismata.library" android:value="my_application" /&gt;
 * </pre>
 * Android may make another activity for the same window, as when a device is
 * turned. What the window holds stays in Rust meanwhile.
 */
public class PrismataActivity extends Activity {
    private static final String WINDOW = "prismata.window";
    private Stage stage;
    private OnBackInvokedCallback back;

    /** Begins the application. Its library has this, by `prismata_shell::android!`. */
    private static native void application();

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        System.loadLibrary(library());
        long was = state == null ? 0 : state.getLong(WINDOW, 0);
        // The process stays when its last window is closed, and is begun again in it.
        if (Stage.needs(was)) application();
        stage = new Stage(this);
        FrameLayout all = new FrameLayout(this);
        all.addView(stage);
        getWindow().setDecorFitsSystemWindows(false);
        getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE);
        // Clear of what the system draws over a window, and of its keyboard.
        all.setOnApplyWindowInsetsListener((v, i) -> {
            Insets in = i.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
            all.setPadding(in.left, in.top, in.right, in.bottom);
            return WindowInsets.CONSUMED;
        });
        setContentView(all);
        // Keys go to a view that has the focus, before any keyboard is shown.
        stage.requestFocus();
        if (!stage.begin(was)) finishAndRemoveTask();
    }

    private String library() {
        try {
            Bundle said = getPackageManager().getActivityInfo(getComponentName(), PackageManager.GET_META_DATA).metaData;
            String name = said == null ? null : said.getString("prismata.library");
            if (name != null) return name;
        } catch (PackageManager.NameNotFoundException e) {
            // An activity that runs is found.
        }
        throw new IllegalStateException("The manifest gives this activity no prismata.library.");
    }

    @Override protected void onSaveInstanceState(Bundle to) {
        super.onSaveInstanceState(to);
        to.putLong(WINDOW, stage.which());
    }

    @Override protected void onStart() { super.onStart(); stage.seen(true); }
    @Override protected void onStop() { stage.seen(false); super.onStop(); }
    /** Android is short of memory, or the window is not seen and what it keeps is wanted elsewhere. */
    @Override public void onTrimMemory(int level) { super.onTrimMemory(level); if (stage != null) stage.spare(); }
    @Override protected void onDestroy() { stage.leave(isFinishing()); super.onDestroy(); }

    @Override public void onWindowFocusChanged(boolean has) { super.onWindowFocusChanged(has); if (!has) stage.away(); }

    /** Whether Back has something to do here. Where it has not, the system shows what is behind. */
    void goesBack(boolean does) {
        if (Build.VERSION.SDK_INT < 33 || does == (back != null)) return;
        OnBackInvokedDispatcher on = getOnBackInvokedDispatcher();
        if (does) {
            back = stage::back;
            on.registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT, back);
        } else {
            on.unregisterOnBackInvokedCallback(back);
            back = null;
        }
    }

    /** Asks for another window, beside this one. */
    void another() {
        startActivity(new Intent(this, getClass())
            .addFlags(Intent.FLAG_ACTIVITY_NEW_DOCUMENT | Intent.FLAG_ACTIVITY_MULTIPLE_TASK | Intent.FLAG_ACTIVITY_LAUNCH_ADJACENT));
    }
}
