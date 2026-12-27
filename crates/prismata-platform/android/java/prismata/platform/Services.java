package prismata.platform;

import android.animation.ValueAnimator;
import android.app.Activity;
import android.app.UiModeManager;
import android.content.BroadcastReceiver;
import android.content.ComponentCallbacks;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.res.Configuration;
import android.database.ContentObserver;
import android.os.Build;
import android.os.Handler;
import android.os.PowerManager;
import android.os.VibrationAttributes;
import android.os.VibrationEffect;
import android.os.Vibrator;
import android.os.VibratorManager;
import android.provider.Settings;
import android.view.HapticFeedbackConstants;
import android.view.View;
import android.view.accessibility.AccessibilityManager;
import java.util.ArrayList;
import java.util.List;

/**
 * The half of prismata-platform that has to be Java: what Android tells only to
 * an object of a Java class. It decides nothing. Used on the main thread.
 *
 * It needs no library but Android's own, so an application takes on nothing
 * with it.
 */
public final class Services {
    private final Activity activity;
    private final Vibrator vibrator;

    public Services(Activity activity) {
        this.activity = activity;
        this.vibrator = Build.VERSION.SDK_INT >= 31
            ? activity.getSystemService(VibratorManager.class).getDefaultVibrator()
            : activity.getSystemService(Vibrator.class);
    }

    /** The panels Android draws. */
    Panels panels() { return new Panels(activity); }

    /** See `Printing.print`. */
    void print(long ticket, String name, String words, int file, String kind) {
        Printing.print(activity, ticket, name, words, file, kind);
    }

    /** Something may have changed. `listener` is the number `listen` was given. */
    private static native void notice(long listener);

    /** What this device is: its version of Android, whether it is a television, whether it can be felt. */
    int[] device() {
        int type = configuration().uiMode & Configuration.UI_MODE_TYPE_MASK;
        return new int[] {
            Build.VERSION.SDK_INT,
            type == Configuration.UI_MODE_TYPE_TELEVISION ? 1 : 0,
            vibrator != null && vibrator.hasVibrator() ? 1 : 0,
            vibrator != null && vibrator.hasAmplitudeControl() ? 1 : 0,
        };
    }

    /** The language that the person wants before all others. */
    String language() { return configuration().getLocales().get(0).toLanguageTag(); }

    private Configuration configuration() {
        return activity.getResources().getConfiguration();
    }

    /**
     * Every setting, in the order Rust reads them. A setting this Android does
     * not have is not a number.
     */
    double[] settings() {
        Configuration now = configuration();
        int night = now.uiMode & Configuration.UI_MODE_NIGHT_MASK;
        AccessibilityManager access = activity.getSystemService(AccessibilityManager.class);
        PowerManager power = activity.getSystemService(PowerManager.class);
        double contrast = Double.NaN;
        if (Build.VERSION.SDK_INT >= 34) {
            contrast = activity.getSystemService(UiModeManager.class).getContrast();
        }
        // The older setting, for text alone. Asking for either is asking for more.
        if (Build.VERSION.SDK_INT >= 36 && access.isHighContrastTextEnabled()) contrast = 1;
        double accent = Double.NaN;
        if (Build.VERSION.SDK_INT >= 31) {
            accent = activity.getColor(android.R.color.system_accent1_500) & 0xFFFFFFL;
        }
        return new double[] {
            night == Configuration.UI_MODE_NIGHT_YES ? 1 : night == Configuration.UI_MODE_NIGHT_NO ? 0 : Double.NaN,
            ValueAnimator.areAnimatorsEnabled() && animatorScale() != 0 ? 0 : 1,
            contrast,
            now.fontScale,
            access.isTouchExplorationEnabled() ? 1 : 0,
            power.isPowerSaveMode() ? 1 : 0,
            power.getCurrentThermalStatus(),
            accent,
        };
    }

    /** What the person set. `ValueAnimator` can still hold an older value when this has changed. */
    private float animatorScale() {
        return Settings.Global.getFloat(activity.getContentResolver(), Settings.Global.ANIMATOR_DURATION_SCALE, 1);
    }

    /** Keeps `notice` coming with this number until the returned object is run. */
    Runnable listen(long listener) {
        List<Runnable> stop = new ArrayList<>();
        ComponentCallbacks changed = new ComponentCallbacks() {
            @Override public void onConfigurationChanged(Configuration now) { notice(listener); }
            @Override public void onLowMemory() { }
        };
        activity.registerComponentCallbacks(changed);
        stop.add(() -> activity.unregisterComponentCallbacks(changed));

        AccessibilityManager access = activity.getSystemService(AccessibilityManager.class);
        AccessibilityManager.TouchExplorationStateChangeListener touch = on -> notice(listener);
        access.addTouchExplorationStateChangeListener(touch);
        stop.add(() -> access.removeTouchExplorationStateChangeListener(touch));

        PowerManager power = activity.getSystemService(PowerManager.class);
        if (Build.VERSION.SDK_INT >= 36) {
            AccessibilityManager.HighContrastTextStateChangeListener text = on -> notice(listener);
            access.addHighContrastTextStateChangeListener(activity.getMainExecutor(), text);
            stop.add(() -> access.removeHighContrastTextStateChangeListener(text));
        }
        PowerManager.OnThermalStatusChangedListener heat = status -> notice(listener);
        power.addThermalStatusListener(activity.getMainExecutor(), heat);
        stop.add(() -> power.removeThermalStatusListener(heat));
        BroadcastReceiver saving = new BroadcastReceiver() {
            @Override public void onReceive(Context context, Intent intent) { notice(listener); }
        };
        activity.registerReceiver(saving, new IntentFilter(PowerManager.ACTION_POWER_SAVE_MODE_CHANGED));
        stop.add(() -> activity.unregisterReceiver(saving));

        // Android has a notice for this from version 13, and an Android TV of
        // version 16 did not send it.
        ContentObserver still = new ContentObserver(new Handler(activity.getMainLooper())) {
            @Override public void onChange(boolean self) { notice(listener); }
        };
        activity.getContentResolver().registerContentObserver(
            Settings.Global.getUriFor(Settings.Global.ANIMATOR_DURATION_SCALE), false, still);
        stop.add(() -> activity.getContentResolver().unregisterContentObserver(still));
        if (Build.VERSION.SDK_INT >= 33) {
            ValueAnimator.DurationScaleChangeListener motion = scale -> notice(listener);
            ValueAnimator.registerDurationScaleChangeListener(motion);
            stop.add(() -> ValueAnimator.unregisterDurationScaleChangeListener(motion));
        }
        if (Build.VERSION.SDK_INT >= 34) {
            UiModeManager modes = activity.getSystemService(UiModeManager.class);
            UiModeManager.ContrastChangeListener contrast = level -> notice(listener);
            modes.addContrastChangeListener(activity.getMainExecutor(), contrast);
            stop.add(() -> modes.removeContrastChangeListener(contrast));
        }
        return () -> {
            for (Runnable one : stop) one.run();
            stop.clear();
        };
    }

    /** Plays times and strengths as touch feedback, so the person's own setting for it rules. */
    boolean wave(long[] times, int[] strengths) {
        return feel(VibrationEffect.createWaveform(times, strengths, -1));
    }

    /** Plays one short tick at a strength, where the motor has it. */
    boolean tick(float strength) {
        int tick = VibrationEffect.Composition.PRIMITIVE_TICK;
        return vibrator.areAllPrimitivesSupported(tick)
            && feel(VibrationEffect.startComposition().addPrimitive(tick, strength).compose());
    }

    @SuppressWarnings("deprecation")
    private boolean feel(VibrationEffect effect) {
        try {
            if (Build.VERSION.SDK_INT >= 33) {
                vibrator.vibrate(effect, VibrationAttributes.createForUsage(VibrationAttributes.USAGE_TOUCH));
            } else {
                vibrator.vibrate(effect, new android.media.AudioAttributes.Builder()
                    .setUsage(android.media.AudioAttributes.USAGE_ASSISTANCE_SONIFICATION).build());
            }
            return true;
        } catch (SecurityException undeclared) {
            // The application has not declared VIBRATE. The view's own
            // constants need no permission.
            return false;
        }
    }

    /** Plays the view's own constant of this name. False where this Android does not have it. */
    boolean constant(String name) {
        View view = activity.getWindow().getDecorView();
        try {
            return view.performHapticFeedback(HapticFeedbackConstants.class.getField(name).getInt(null));
        } catch (ReflectiveOperationException newer) {
            return false;
        }
    }
}
