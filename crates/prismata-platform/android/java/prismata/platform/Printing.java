package prismata.platform;

import android.app.Activity;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Color;
import android.graphics.Rect;
import android.graphics.pdf.PdfDocument;
import android.os.Bundle;
import android.os.CancellationSignal;
import android.os.Handler;
import android.os.Looper;
import android.os.ParcelFileDescriptor;
import android.print.PageRange;
import android.print.PrintAttributes;
import android.print.PrintDocumentAdapter;
import android.print.PrintDocumentInfo;
import android.print.PrintJob;
import android.print.PrintManager;
import android.print.pdf.PrintedPdfDocument;
import android.text.Layout;
import android.text.StaticLayout;
import android.text.TextPaint;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;

/** Prints words, a picture or a PDF. Android prints only PDFs, so the first two are drawn as one. */
final class Printing extends PrintDocumentAdapter {
    private final Activity activity;
    private final long ticket;
    private final String name, words;
    private final Bitmap picture;
    private final int pdf;
    private PrintAttributes paper;
    private PrintJob job;

    private Printing(Activity activity, long ticket, String name, String words, Bitmap picture, int pdf) {
        this.activity = activity; this.ticket = ticket; this.name = name; this.words = words; this.picture = picture; this.pdf = pdf;
    }

    /** Exactly one of `words` and `file`; `file` is a descriptor that becomes this one's own, or -1. */
    static void print(Activity activity, long ticket, String name, String words, int file, String kind) {
        PrintManager printer = activity.getSystemService(PrintManager.class);
        if (printer == null) { close(file); Panels.reply(ticket, Panels.UNSUPPORTED); return; }
        Bitmap picture = null;
        if (words == null && !"application/pdf".equals(kind)) {
            try (InputStream in = new ParcelFileDescriptor.AutoCloseInputStream(ParcelFileDescriptor.adoptFd(file))) { picture = BitmapFactory.decodeStream(in); }
            catch (IOException unread) { /* No picture. */ }
            if (picture == null) { Panels.reply(ticket, Panels.NOTHING_SET_UP); return; }
            file = -1;
        }
        Printing adapter = new Printing(activity, ticket, name, words, picture, file);
        adapter.job = printer.print(name, adapter, null);
    }

    private static void close(int file) {
        if (file >= 0) try { ParcelFileDescriptor.adoptFd(file).close(); } catch (IOException gone) { /* Closed already. */ }
    }

    @Override public void onLayout(PrintAttributes old, PrintAttributes now, CancellationSignal stop, LayoutResultCallback told, Bundle extras) {
        paper = now;
        if (stop.isCanceled()) { told.onLayoutCancelled(); return; }
        told.onLayoutFinished(new PrintDocumentInfo.Builder(name).setContentType(PrintDocumentInfo.CONTENT_TYPE_DOCUMENT).build(), !now.equals(old));
    }

    @Override public void onWrite(PageRange[] pages, ParcelFileDescriptor to, CancellationSignal stop, WriteResultCallback told) {
        try (OutputStream out = new FileOutputStream(to.getFileDescriptor())) {
            if (pdf >= 0) copy(out); else draw(out);
            told.onWriteFinished(new PageRange[] {PageRange.ALL_PAGES});
        } catch (IOException failed) {
            told.onWriteFailed(null);
        }
    }

    /** Asked again when the paper changes, so the file is read from its start each time. */
    private void copy(OutputStream out) throws IOException {
        try (ParcelFileDescriptor again = ParcelFileDescriptor.fromFd(pdf); FileInputStream in = new FileInputStream(again.getFileDescriptor())) {
            in.getChannel().position(0);
            byte[] part = new byte[1 << 16];
            for (int n; (n = in.read(part)) > 0; ) out.write(part, 0, n);
        }
    }

    private void draw(OutputStream out) throws IOException {
        PrintedPdfDocument made = new PrintedPdfDocument(activity, paper);
        try {
            Rect room = new Rect(made.getPageContentRect());
            if (picture != null) {
                PdfDocument.Page page = made.startPage(0);
                // As large as fits, and never larger than it is.
                float scale = Math.min(1, Math.min(room.width() / (float) picture.getWidth(), room.height() / (float) picture.getHeight()));
                int w = Math.round(picture.getWidth() * scale), h = Math.round(picture.getHeight() * scale);
                int x = room.left + (room.width() - w) / 2, y = room.top + (room.height() - h) / 2;
                page.getCanvas().drawBitmap(picture, null, new Rect(x, y, x + w, y + h), null);
                made.finishPage(page);
            } else {
                // "Save as PDF" asks for no margin at all. A page is measured in
                // 72nds of an inch, and an inch is what a Mac leaves by itself.
                int inch = 72, wide = Math.round(paper.getMediaSize().getWidthMils() * 72 / 1000f), tall = Math.round(paper.getMediaSize().getHeightMils() * 72 / 1000f);
                room.set(Math.max(room.left, inch), Math.max(room.top, inch), Math.min(room.right, wide - inch), Math.min(room.bottom, tall - inch));
                TextPaint ink = new TextPaint(TextPaint.ANTI_ALIAS_FLAG);
                ink.setColor(Color.BLACK);
                Layout lines = StaticLayout.Builder.obtain(words, 0, words.length(), ink, room.width()).build();
                int line = 0, number = 0;
                do {
                    int top = lines.getLineTop(line), last = line;
                    while (last < lines.getLineCount() && lines.getLineBottom(last) - top <= room.height()) last++;
                    last = Math.max(last, line + 1);
                    PdfDocument.Page page = made.startPage(number++);
                    page.getCanvas().translate(room.left, room.top - top);
                    page.getCanvas().clipRect(0, top, room.width(), lines.getLineBottom(last - 1));
                    lines.draw(page.getCanvas());
                    made.finishPage(page);
                    line = last;
                } while (line < lines.getLineCount());
            }
            made.writeTo(out);
        } finally {
            made.close();
        }
    }

    @Override public void onFinish() {
        close(pdf);
        // The job learns that it was cancelled a moment after this.
        new Handler(Looper.getMainLooper()).postDelayed(() -> Panels.reply(ticket,
            job == null || job.isFailed() ? Panels.FAILED : job.isQueued() || job.isStarted() || job.isBlocked() || job.isCompleted() ? Panels.DONE : Panels.CANCELLED), 500);
    }
}
