package prismata.platform;

import android.content.ClipData;
import android.content.ClipDescription;
import android.content.ClipboardManager;
import android.content.Context;

/** Android's clipboard, for words. It is read only when a person pastes: Android tells them each time. */
final class Board {
    private Board() {}

    private static ClipboardManager of(Context context) { return context.getSystemService(ClipboardManager.class); }

    /** Whether there are words on it. This does not read them. */
    static boolean has(Context context) {
        ClipDescription what = of(context).getPrimaryClipDescription();
        return what != null && what.hasMimeType("text/*");
    }

    static String words(Context context) {
        ClipData held = has(context) ? of(context).getPrimaryClip() : null;
        if (held == null || held.getItemCount() == 0) return null;
        CharSequence words = held.getItemAt(0).coerceToText(context);
        return words == null ? null : words.toString();
    }

    static void put(Context context, String words) { of(context).setPrimaryClip(ClipData.newPlainText("", words)); }
}
