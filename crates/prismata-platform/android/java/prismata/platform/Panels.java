package prismata.platform;

import android.Manifest;
import android.app.Activity;
import android.app.Fragment;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.ActivityNotFoundException;
import android.content.BroadcastReceiver;
import android.content.ClipData;
import android.content.ContentResolver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.PackageManager;
import android.database.Cursor;
import android.hardware.biometrics.BiometricManager.Authenticators;
import android.hardware.biometrics.BiometricPrompt;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.CancellationSignal;
import android.os.Handler;
import android.os.Looper;
import android.os.ParcelFileDescriptor;
import android.provider.DocumentsContract;
import android.provider.MediaStore;
import android.provider.OpenableColumns;
import android.webkit.MimeTypeMap;
import java.io.File;
import java.io.FileNotFoundException;
import java.util.ArrayList;
import java.util.List;

/**
 * The panels Android draws. Each is tried, and answers once with a number that
 * Rust gave it. Used on the main thread.
 */
final class Panels {
    // The answers, as `android/panels.rs` reads them.
    static final int FILES = 0, DONE = 1, CANCELLED = 2, DENIED = 3, UNDECLARED = 4, NOTHING_SET_UP = 5, FAILED = 6, UNSUPPORTED = 7;

    private static final int ASK = 1;

    static native void reply(long ticket, int answer, String[] names, String[] addresses);

    static void reply(long ticket, int answer) { reply(ticket, answer, new String[0], new String[0]); }

    /**
     * Hears what an activity it started came back with. The system makes it
     * again with the activity, as when the screen turns, so all it knows is in
     * its arguments.
     */
    @SuppressWarnings("deprecation")
    public static final class Ear extends Fragment {
        @Override public void onCreate(Bundle state) {
            super.onCreate(state);
            if (state != null) return;
            Bundle asked = getArguments();
            String permission = asked.getString("permission");
            try {
                if (permission != null) requestPermissions(new String[] {permission}, ASK);
                else startActivityForResult(asked.getParcelable("intent"), ASK);
            } catch (ActivityNotFoundException nobody) {
                end(UNSUPPORTED);
            } catch (RuntimeException refused) {
                end(FAILED);
            }
        }

        private void end(int answer) {
            reply(getArguments().getLong("ticket"), answer);
            leave();
        }

        private void leave() {
            getFragmentManager().beginTransaction().remove(this).commitAllowingStateLoss();
        }

        @Override public void onActivityResult(int code, int result, Intent data) {
            long ticket = getArguments().getLong("ticket");
            if (getArguments().getBoolean("share")) {
                // A chooser says "cancelled" whatever was done; who was chosen
                // comes by itself, a moment before or after.
                new Handler(Looper.getMainLooper()).postDelayed(() -> reply(ticket, CANCELLED), 1000);
                leave();
                return;
            }
            List<Uri> found = new ArrayList<>();
            ClipData many = data == null ? null : data.getClipData();
            if (many != null) for (int i = 0; i < many.getItemCount(); i++) found.add(many.getItemAt(i).getUri());
            else if (data != null && data.getData() != null) found.add(data.getData());
            if (result != Activity.RESULT_OK || found.isEmpty()) {
                end(CANCELLED);
                return;
            }
            ContentResolver content = getActivity().getContentResolver();
            String[] names = new String[found.size()], addresses = new String[found.size()];
            for (int i = 0; i < names.length; i++) {
                names[i] = name(content, found.get(i));
                addresses[i] = found.get(i).toString();
            }
            reply(ticket, FILES, names, addresses);
            leave();
        }

        @Override public void onRequestPermissionsResult(int code, String[] asked, int[] given) {
            // Nothing given at all is a request that was broken off.
            end(given.length == 0 ? CANCELLED : given[0] == PackageManager.PERMISSION_GRANTED ? DONE : DENIED);
        }
    }

    private final Activity activity;

    Panels(Activity activity) { this.activity = activity; }

    @SuppressWarnings("deprecation")
    private void ask(long ticket, Intent intent, String permission, boolean share) {
        Bundle asked = new Bundle();
        asked.putLong("ticket", ticket);
        asked.putParcelable("intent", intent);
        asked.putString("permission", permission);
        asked.putBoolean("share", share);
        Ear ear = new Ear();
        ear.setArguments(asked);
        activity.getFragmentManager().beginTransaction().add(ear, null).commitAllowingStateLoss();
    }

    private static Intent kinds(Intent intent, String[] kinds) {
        if (kinds.length == 1) return intent.setType(kinds[0]);
        intent.setType("*/*");
        if (kinds.length > 1) intent.putExtra(Intent.EXTRA_MIME_TYPES, kinds);
        return intent;
    }

    void openFile(long ticket, String[] kinds, boolean many) {
        ask(ticket, kinds(new Intent(Intent.ACTION_OPEN_DOCUMENT), kinds)
            .addCategory(Intent.CATEGORY_OPENABLE).putExtra(Intent.EXTRA_ALLOW_MULTIPLE, many), null, false);
    }

    void saveFile(long ticket, String name) {
        ask(ticket, new Intent(Intent.ACTION_CREATE_DOCUMENT).setType(kind(name))
            .addCategory(Intent.CATEGORY_OPENABLE).putExtra(Intent.EXTRA_TITLE, name), null, false);
    }

    void chooseFolder(long ticket) {
        ask(ticket, new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE), null, false);
    }

    /** `most` is 0 for no limit. */
    void choosePhotos(long ticket, int most) {
        if (Build.VERSION.SDK_INT < 33) {
            openFile(ticket, new String[] {"image/*", "video/*"}, most != 1);
            return;
        }
        int limit = MediaStore.getPickImagesMaxLimit();
        int max = most == 0 ? limit : Math.min(most, limit);
        Intent pick = new Intent(MediaStore.ACTION_PICK_IMAGES);
        // Android refuses "at most one": leaving it out says that.
        if (max > 1) pick.putExtra(MediaStore.EXTRA_PICK_IMAGES_MAX, max);
        ask(ticket, pick, null, false);
    }

    /** Shares words, and files by their addresses. */
    void share(long ticket, String words, String[] addresses) {
        ArrayList<Uri> files = new ArrayList<>();
        for (String address : addresses) files.add(Uri.parse(address));
        Intent send = new Intent(files.size() > 1 ? Intent.ACTION_SEND_MULTIPLE : Intent.ACTION_SEND);
        if (!words.isEmpty()) send.putExtra(Intent.EXTRA_TEXT, words);
        String kind = "text/plain";
        if (!files.isEmpty()) {
            kind = activity.getContentResolver().getType(files.get(0));
            for (Uri file : files) if (kind == null || !kind.equals(activity.getContentResolver().getType(file))) kind = "*/*";
            if (files.size() > 1) send.putParcelableArrayListExtra(Intent.EXTRA_STREAM, files);
            else send.putExtra(Intent.EXTRA_STREAM, files.get(0));
            ClipData leave = ClipData.newRawUri(null, files.get(0));
            for (int i = 1; i < files.size(); i++) leave.addItem(new ClipData.Item(files.get(i)));
            send.setClipData(leave);
            send.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        }
        send.setType(kind);

        String told = activity.getPackageName() + ".prismata.SHARED." + ticket;
        Context app = activity.getApplicationContext();
        BroadcastReceiver chosen = new BroadcastReceiver() {
            @Override public void onReceive(Context context, Intent intent) {
                app.unregisterReceiver(this);
                reply(ticket, DONE);
            }
        };
        IntentFilter filter = new IntentFilter(told);
        if (Build.VERSION.SDK_INT >= 33) app.registerReceiver(chosen, filter, Context.RECEIVER_NOT_EXPORTED);
        else app.registerReceiver(chosen, filter);
        // The chooser writes who was chosen into it, so it has to be mutable;
        // it names this application alone.
        int flags = PendingIntent.FLAG_ONE_SHOT | (Build.VERSION.SDK_INT >= 31 ? PendingIntent.FLAG_MUTABLE : 0);
        PendingIntent tell = PendingIntent.getBroadcast(app, 0, new Intent(told).setPackage(app.getPackageName()), flags);
        ask(ticket, Intent.createChooser(send, null, tell.getIntentSender()), null, true);
    }

    void leaveToNotify(long ticket) {
        if (Build.VERSION.SDK_INT < 33) {
            boolean on = activity.getSystemService(NotificationManager.class).areNotificationsEnabled();
            reply(ticket, on ? DONE : DENIED);
        } else if (!declares(Manifest.permission.POST_NOTIFICATIONS)) {
            reply(ticket, UNDECLARED);
        } else {
            ask(ticket, null, Manifest.permission.POST_NOTIFICATIONS, false);
        }
    }

    private boolean declares(String permission) {
        try {
            String[] all = activity.getPackageManager()
                .getPackageInfo(activity.getPackageName(), PackageManager.GET_PERMISSIONS).requestedPermissions;
            if (all != null) for (String one : all) if (one.equals(permission)) return true;
        } catch (PackageManager.NameNotFoundException impossible) { /* It is this application. */ }
        return false;
    }

    void confirmPerson(long ticket, String reason) {
        if (!declares(Manifest.permission.USE_BIOMETRIC)) {
            reply(ticket, UNDECLARED);
            return;
        }
        new BiometricPrompt.Builder(activity).setTitle(reason)
            .setAllowedAuthenticators(Authenticators.BIOMETRIC_STRONG | Authenticators.DEVICE_CREDENTIAL).build()
            .authenticate(new CancellationSignal(), activity.getMainExecutor(), new BiometricPrompt.AuthenticationCallback() {
                @Override public void onAuthenticationSucceeded(BiometricPrompt.AuthenticationResult result) { reply(ticket, DONE); }
                @Override public void onAuthenticationError(int why, CharSequence words) {
                    switch (why) {
                        case BiometricPrompt.BIOMETRIC_ERROR_USER_CANCELED:
                        case BiometricPrompt.BIOMETRIC_ERROR_CANCELED: reply(ticket, CANCELLED); break;
                        case BiometricPrompt.BIOMETRIC_ERROR_LOCKOUT:
                        case BiometricPrompt.BIOMETRIC_ERROR_LOCKOUT_PERMANENT: reply(ticket, DENIED); break;
                        case BiometricPrompt.BIOMETRIC_ERROR_NO_BIOMETRICS:
                        case BiometricPrompt.BIOMETRIC_ERROR_HW_NOT_PRESENT:
                        case BiometricPrompt.BIOMETRIC_ERROR_HW_UNAVAILABLE:
                        case BiometricPrompt.BIOMETRIC_ERROR_NO_DEVICE_CREDENTIAL: reply(ticket, NOTHING_SET_UP); break;
                        default: reply(ticket, FAILED);
                    }
                }
            });
    }

    // ----------------------------------------------------------- documents

    /** Opens what is at an address, as a file that Rust owns from here on. */
    int open(String address, String mode) throws FileNotFoundException {
        ParcelFileDescriptor file = activity.getContentResolver().openFileDescriptor(Uri.parse(address), mode);
        if (file == null) throw new FileNotFoundException(address);
        return file.detachFd();
    }

    /** What is in a folder: name, address, name, address. */
    String[] list(String address) {
        Uri folder = Uri.parse(address);
        // The folder the person chose, or one inside it.
        String id = DocumentsContract.isDocumentUri(activity, folder)
            ? DocumentsContract.getDocumentId(folder) : DocumentsContract.getTreeDocumentId(folder);
        List<String> found = new ArrayList<>();
        try (Cursor rows = activity.getContentResolver().query(
                DocumentsContract.buildChildDocumentsUriUsingTree(folder, id),
                new String[] {DocumentsContract.Document.COLUMN_DISPLAY_NAME, DocumentsContract.Document.COLUMN_DOCUMENT_ID},
                null, null, null)) {
            while (rows != null && rows.moveToNext()) {
                found.add(rows.getString(0));
                found.add(DocumentsContract.buildDocumentUriUsingTree(folder, rows.getString(1)).toString());
            }
        }
        return found.toArray(new String[0]);
    }

    /** The address another application may read one of this application's own files at. */
    String lend(String path) { return Lender.address(activity, new File(path)).toString(); }

    static String kind(String name) {
        int dot = name.lastIndexOf('.');
        String kind = dot < 0 ? null : MimeTypeMap.getSingleton().getMimeTypeFromExtension(name.substring(dot + 1).toLowerCase(java.util.Locale.ROOT));
        return kind == null ? "application/octet-stream" : kind;
    }

    static String name(ContentResolver content, Uri file) {
        try (Cursor row = content.query(file, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (row != null && row.moveToFirst() && row.getString(0) != null) return row.getString(0);
        } catch (RuntimeException unnamed) { /* A folder has no such column. */ }
        String last = file.getLastPathSegment();
        return last == null ? "" : last.substring(Math.max(last.lastIndexOf('/'), last.lastIndexOf(':')) + 1);
    }
}
