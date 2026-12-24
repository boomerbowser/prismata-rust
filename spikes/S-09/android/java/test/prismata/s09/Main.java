package test.prismata.s09;

import android.animation.ValueAnimator;
import android.app.Activity;
import android.app.NotificationManager;
import android.app.UiModeManager;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.PackageManager;
import android.content.pm.ShortcutManager;
import android.content.res.Configuration;
import android.database.ContentObserver;
import android.graphics.RuntimeShader;
import android.hardware.Sensor;
import android.hardware.SensorManager;
import android.hardware.biometrics.BiometricManager;
import android.net.Uri;
import android.os.Bundle;
import android.os.Handler;
import android.os.PowerManager;
import android.os.VibrationEffect;
import android.os.Vibrator;
import android.os.VibratorManager;
import android.provider.MediaStore;
import android.provider.Settings;
import android.util.Log;
import android.view.Display;
import android.view.View;
import android.view.ViewConfiguration;
import android.view.WindowInsets;
import android.view.WindowInsetsAnimation;
import android.view.WindowManager;
import android.view.accessibility.AccessibilityManager;
import java.util.Calendar;
import java.util.List;
import java.util.Locale;

/** The services of design 04 §4 on Android. Asked once at the start, then the settings again whenever the system says so. */
public final class Main extends Activity {
    static void say(String service, String asked, Object answer) { Log.i("s09", "{\"service\":\"" + service + "\",\"asked\":\"" + asked + "\",\"answer\":\"" + answer + "\"}"); }
    interface Ask { Object get() throws Throwable; }
    static void ask(String service, String asked, Ask a) { Object r; try { r = a.get(); } catch (Throwable t) { r = "failed: " + t.getClass().getSimpleName() + " " + t.getMessage(); } say(service, asked, r); }
    private String settings() {
        Configuration c = getResources().getConfiguration(); UiModeManager ui = getSystemService(UiModeManager.class); AccessibilityManager a = getSystemService(AccessibilityManager.class); PowerManager p = getSystemService(PowerManager.class);
        return ((c.uiMode & Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES ? "dark" : "light") + ", text " + c.fontScale + ", bold " + (c.fontWeightAdjustment > 0) + ", contrast " + ui.getContrast() + ", animator scale " + ValueAnimator.getDurationScale() + ", animations " + ValueAnimator.areAnimatorsEnabled() + ", high-contrast text " + a.isHighContrastTextEnabled() + ", touch exploration " + a.isTouchExplorationEnabled() + ", power save " + p.isPowerSaveMode() + ", " + c.getLocales().toLanguageTags() + (c.getLayoutDirection() == View.LAYOUT_DIRECTION_RTL ? " right to left" : " left to right") + ", density " + c.densityDpi;
    }
    private void told(String how) { say("told", how, settings()); }
    @Override public void onConfigurationChanged(Configuration c) { super.onConfigurationChanged(c); told("onConfigurationChanged"); }
    @Override public void onTrimMemory(int level) { super.onTrimMemory(level); say("told", "onTrimMemory", level); }
    @Override protected void onNewIntent(Intent i) { super.onNewIntent(i); String which = i.getStringExtra("open"); if (which != null) open(which); }
    /** Opens one of the system's own panels. Nothing asks beforehand whether it exists: it is tried, and a refusal is an answer. */
    private void open(String which) {
        try { switch (which) {
            case "file" -> startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT).setType("*/*").addCategory(Intent.CATEGORY_OPENABLE), 1);
            case "save" -> startActivityForResult(new Intent(Intent.ACTION_CREATE_DOCUMENT).setType("text/plain").putExtra(Intent.EXTRA_TITLE, "s09.txt"), 2);
            case "folder" -> startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE), 3);
            case "photos" -> startActivityForResult(new Intent(MediaStore.ACTION_PICK_IMAGES), 4);
            case "share" -> startActivity(Intent.createChooser(new Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, "S-09"), null));
            case "print" -> { android.webkit.WebView w = new android.webkit.WebView(this); w.loadData("S-09", "text/plain", null); getSystemService(android.print.PrintManager.class).print("S-09", w.createPrintDocumentAdapter("S-09"), null); }
            case "notify" -> requestPermissions(new String[] {"android.permission.POST_NOTIFICATIONS"}, 5);
            case "biometric" -> new android.hardware.biometrics.BiometricPrompt.Builder(this).setTitle("S-09").setAllowedAuthenticators(BiometricManager.Authenticators.BIOMETRIC_STRONG | BiometricManager.Authenticators.DEVICE_CREDENTIAL).build().authenticate(new android.os.CancellationSignal(), getMainExecutor(), new android.hardware.biometrics.BiometricPrompt.AuthenticationCallback() { @Override public void onAuthenticationError(int c, CharSequence t) { say("came back", "biometric", c + " " + t); } });
            default -> say("opened", which, "unknown"); }
            say("opened", which, "asked"); } catch (Throwable t) { say("opened", which, "failed: " + t); }
    }
    @Override protected void onActivityResult(int r, int c, Intent d) { super.onActivityResult(r, c, d); say("came back", "" + r, (c == RESULT_OK ? "chosen" : "cancelled") + ", data " + (d != null)); }
    @Override public void onRequestPermissionsResult(int r, String[] p, int[] g) { say("came back", "" + r, g.length > 0 && g[0] == 0 ? "allowed" : "refused"); }
    @Override protected void onStop() { super.onStop(); say("told", "onStop", ""); }
    @Override protected void onCreate(Bundle state) {
        super.onCreate(state); View v = new View(this); setContentView(v); say("settings", "Configuration, UiModeManager, AccessibilityManager, ValueAnimator, PowerManager", settings());
        ValueAnimator.registerDurationScaleChangeListener(s -> told("DurationScaleChangeListener")); getSystemService(UiModeManager.class).addContrastChangeListener(getMainExecutor(), f -> told("ContrastChangeListener"));
        AccessibilityManager a = getSystemService(AccessibilityManager.class); a.addTouchExplorationStateChangeListener(on -> told("TouchExplorationStateChangeListener")); try { a.addHighContrastTextStateChangeListener(getMainExecutor(), on -> told("HighContrastTextStateChangeListener")); } catch (Throwable t) { say("high-contrast text", "listener", "failed: " + t); }
        registerReceiver(new BroadcastReceiver() { @Override public void onReceive(Context c, Intent i) { told(i.getAction()); } }, new IntentFilter(PowerManager.ACTION_POWER_SAVE_MODE_CHANGED));
        PowerManager p = getSystemService(PowerManager.class); p.addThermalStatusListener(s -> say("told", "ThermalStatusListener", s)); ask("thermal state", "PowerManager", () -> p.getCurrentThermalStatus());
        getContentResolver().registerContentObserver(Settings.Secure.getUriFor("reduce_transparency"), false, new ContentObserver(new Handler(getMainLooper())) { @Override public void onChange(boolean self) { say("told", "a change to reduce_transparency", Settings.Secure.getInt(getContentResolver(), "reduce_transparency", -1)); } });
        Display d = getDisplay(); ask("refresh rate", "Display", () -> { StringBuilder b = new StringBuilder(d.getRefreshRate() + " Hz now, modes"); for (Display.Mode m : d.getSupportedModes()) b.append(' ').append(m.getRefreshRate()); return b + ", wide colour " + d.isWideColorGamut() + ", HDR " + d.isHdr(); });
        ask("window blur", "WindowManager.isCrossWindowBlurEnabled", () -> getSystemService(WindowManager.class).isCrossWindowBlurEnabled()); ask("dynamic colour", "system_accent1_500", () -> Integer.toHexString(getColor(android.R.color.system_accent1_500)).length() == 8 ? "a colour" : "none"); ask("own shader", "RuntimeShader", () -> { new RuntimeShader("half4 main(float2 p) { return half4(1); }"); return "compiles"; });
        ask("calendar and hours", "Calendar, DateFormat", () -> "weekday " + Calendar.getInstance(Locale.getDefault()).getFirstDayOfWeek() + ", 24 hours " + android.text.format.DateFormat.is24HourFormat(this));
        v.setOnApplyWindowInsetsListener((w, i) -> { android.graphics.Insets b = i.getInsets(WindowInsets.Type.systemBars()), k = i.getInsets(WindowInsets.Type.ime()); say("insets", "WindowInsets", "bars " + b.top + " " + b.bottom + ", cut-out " + (i.getDisplayCutout() != null) + ", corners " + (i.getRoundedCorner(0) == null ? "none" : i.getRoundedCorner(0).getRadius()) + ", keyboard " + k.bottom); return i; });
        v.setWindowInsetsAnimationCallback(new WindowInsetsAnimation.Callback(WindowInsetsAnimation.Callback.DISPATCH_MODE_STOP) { int n; @Override public WindowInsets onProgress(WindowInsets i, List<WindowInsetsAnimation> l) { n++; return i; } @Override public void onEnd(WindowInsetsAnimation x) { say("keyboard's own curve", "WindowInsetsAnimation", n + " steps in " + x.getDurationMillis() + " ms, " + x.getInterpolator().getClass().getSimpleName()); n = 0; } });
        Vibrator vib = getSystemService(VibratorManager.class).getDefaultVibrator(); ask("haptics", "Vibrator", () -> "has " + vib.hasVibrator() + ", amplitude " + vib.hasAmplitudeControl() + ", primitives " + vib.areAllPrimitivesSupported(VibrationEffect.Composition.PRIMITIVE_CLICK, VibrationEffect.Composition.PRIMITIVE_TICK) + ", envelopes " + (android.os.Build.VERSION.SDK_INT >= 36 && vib.areEnvelopeEffectsSupported()));
        ask("haptic envelopes", "Vibrator, API 36", () -> "supported " + vib.areEnvelopeEffectsSupported() + ", tick and thud " + vib.areAllPrimitivesSupported(VibrationEffect.Composition.PRIMITIVE_LOW_TICK, VibrationEffect.Composition.PRIMITIVE_THUD)); ask("biometric confirmation", "BiometricManager.canAuthenticate", () -> getSystemService(BiometricManager.class).canAuthenticate(BiometricManager.Authenticators.BIOMETRIC_STRONG) + " (0 is ready, 11 is none enrolled)"); ask("attitude", "TYPE_GAME_ROTATION_VECTOR", () -> getSystemService(SensorManager.class).getDefaultSensor(Sensor.TYPE_GAME_ROTATION_VECTOR) != null);
        PackageManager pm = getPackageManager(); String[][] intents = {{"open a file", Intent.ACTION_OPEN_DOCUMENT, "*/*"}, {"save a file", Intent.ACTION_CREATE_DOCUMENT, "text/plain"}, {"choose a folder", Intent.ACTION_OPEN_DOCUMENT_TREE, null}, {"choose photos", MediaStore.ACTION_PICK_IMAGES, "image/*"}, {"share", Intent.ACTION_SEND, "text/plain"}};
        for (String[] i : intents) ask(i[0], i[1], () -> { Intent in = new Intent(i[1]); if (i[2] != null) in.setType(i[2]); return in.resolveActivity(pm) != null ? "answered" : "nobody"; }); ask("open a URL", "ACTION_VIEW", () -> new Intent(Intent.ACTION_VIEW, Uri.parse("https://example.com")).resolveActivity(pm) != null ? "answered" : "nobody");
        ask("print", "PrintManager", () -> getSystemService(android.print.PrintManager.class) != null); ask("notifications", "NotificationManager", () -> "allowed " + getSystemService(NotificationManager.class).areNotificationsEnabled()); ask("shortcuts", "ShortcutManager", () -> getSystemService(ShortcutManager.class).getMaxShortcutCountPerActivity()); ask("passkeys", "CredentialManager", () -> getSystemService(android.credentials.CredentialManager.class) != null); ask("media session", "MediaSession", () -> { var m = new android.media.session.MediaSession(this, "s09"); m.release(); return "made"; }); ask("picture in picture", "FEATURE_PICTURE_IN_PICTURE", () -> pm.hasSystemFeature(PackageManager.FEATURE_PICTURE_IN_PICTURE));
        ask("clipboard", "ClipboardManager", () -> getSystemService(android.content.ClipboardManager.class) != null); ask("send to another device", "MediaRouter2", () -> android.media.MediaRouter2.getInstance(this) != null); ask("play video", "MediaCodecList", () -> new android.media.MediaCodecList(android.media.MediaCodecList.REGULAR_CODECS).getCodecInfos().length + " codecs"); ask("payment", "a wallet application", () -> pm.getPackageInfo("com.google.android.apps.walletnfcrel", 0) != null); ask("fold", "FEATURE_SENSOR_HINGE_ANGLE", () -> pm.hasSystemFeature(PackageManager.FEATURE_SENSOR_HINGE_ANGLE));
        ViewConfiguration vc = ViewConfiguration.get(this); ask("scroll physics", "ViewConfiguration, ScrollFeedbackProvider", () -> "friction " + ViewConfiguration.getScrollFriction() + ", slop " + vc.getScaledTouchSlop() + ", fling " + vc.getScaledMinimumFlingVelocity() + " to " + vc.getScaledMaximumFlingVelocity()); say("asked", "all", "done");
        new Handler(getMainLooper()).postDelayed(() -> say("window blur", "again, after a moment", getSystemService(WindowManager.class).isCrossWindowBlurEnabled()), 500);
    }
}
