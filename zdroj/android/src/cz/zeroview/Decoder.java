package cz.zeroview;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Matrix;
import android.media.ExifInterface;
import android.net.Uri;
import android.os.Build;

import java.io.DataInputStream;
import java.io.EOFException;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;

/** Čtení obrázku: pomocný program (stejné jádro jako na počítači) běží zvlášť, takže ani vadný soubor aplikaci neshodí. */
final class Decoder extends Thread {
  interface Sink {
    /** Další snímek; volá se z vlákna čtení. full = kolikrát je původní obrázek větší než tenhle. */
    void frame(Decoder d, Bitmap b, float full, boolean first);
    void failed(Decoder d, String text);
  }
  private final Context ctx; private final Uri uri; private final String ext; private final Sink sink;
  private volatile boolean stop; private volatile Process proc; private boolean paused; private int small;

  Decoder(Context c, Uri u, String ext, Sink s) { ctx = c.getApplicationContext(); uri = u; this.ext = ext; sink = s; setDaemon(true); }
  /** Stačí malý náhled. */
  void small(int side) { small = side; }
  void end() { stop = true; Process p = proc; if (p != null) p.destroy(); synchronized (this) { paused = false; notifyAll(); } interrupt(); }
  synchronized void pause(boolean on) { paused = on; notifyAll(); }
  private synchronized void breathe() throws InterruptedException { while (paused && !stop) wait(); }

  @Override public void run() {
    String err;
    try { err = helper(); } catch (IOException e) { err = ""; } catch (InterruptedException e) { return; } catch (OutOfMemoryError e) { err = "Obrázek je na tenhle telefon moc velký."; }
    if (stop || err == null) return;
    // záloha: co umí sám Android
    try { Bitmap b = system(); if (b != null) { if (!stop) sink.frame(this, b, 1, true); return; } } catch (Throwable ignored) { }
    if (!stop) sink.failed(this, err.isEmpty() ? "Obrázek se nepodařilo přečíst." : err);
  }

  /** null = v pořádku, jinak důvod. */
  private String helper() throws IOException, InterruptedException {
    final InputStream in;
    try { in = ctx.getContentResolver().openInputStream(uri); } catch (SecurityException e) { return "K tomuhle souboru nemám přístup."; }
    if (in == null) return "Soubor už tu není.";
    boolean big = Build.VERSION.SDK_INT >= 28;
    final Process p;
    try {
      p = new ProcessBuilder(new File(ctx.getApplicationInfo().nativeLibraryDir, "libzvdec.so").getPath(), "-", ext, small > 0 ? String.valueOf(small) : big ? "8192" : "4096", big ? "20000000" : "12000000").start();
    } catch (IOException e) { in.close(); throw e; }
    proc = p;
    Thread feed = new Thread() { @Override public void run() {
      try { OutputStream o = p.getOutputStream(); byte[] b = new byte[1 << 16]; int n; while ((n = in.read(b)) > 0) o.write(b, 0, n); o.close(); } catch (IOException ignored) { } finally { try { in.close(); } catch (IOException ignored) { } }
    } };
    feed.setDaemon(true); feed.start();
    new Thread() { { setDaemon(true); } @Override public void run() { try { InputStream e = p.getErrorStream(); byte[] b = new byte[1024]; while (e.read(b) > 0) { } } catch (IOException ignored) { } } }.start();
    boolean shown = false;
    try {
      DataInputStream o = new DataInputStream(p.getInputStream());
      byte[] h = new byte[28]; int got = 0, n;
      while (got < 28 && (n = o.read(h, got, 28 - got)) > 0) got += n;
      if (got < 4 || h[0] != 'Z' || h[1] != 'V') { // místo obrázku věta, proč to nejde
        java.io.ByteArrayOutputStream t = new java.io.ByteArrayOutputStream(); t.write(h, 0, got); byte[] b = new byte[256]; while ((n = o.read(b)) > 0) t.write(b, 0, n);
        String s = new String(t.toByteArray(), "UTF-8").trim(); return s.startsWith("CHYBA ") ? s.substring(6).replace("počítač", "telefon") : "";
      }
      ByteBuffer H = ByteBuffer.wrap(h).order(ByteOrder.LITTLE_ENDIAN);
      int w = H.getInt(4), hh = H.getInt(8), ow = H.getInt(12); boolean anim = H.getInt(24) != 0;
      if (w <= 0 || hh <= 0 || (long) w * hh > 25000000L) return "";
      float full = Math.max(1f, (float) ow / w);
      ByteBuffer px = ByteBuffer.allocateDirect(w * hh * 4); byte[] b = new byte[1 << 18], t = new byte[4]; Bitmap[] two = new Bitmap[anim ? 3 : 1];
      long next = System.currentTimeMillis();
      for (int i = 0; !stop; i++) {
        try { o.readFully(t); } catch (EOFException e) { break; }
        int wait = ByteBuffer.wrap(t).order(ByteOrder.LITTLE_ENDIAN).getInt();
        px.clear(); while (px.hasRemaining()) { n = o.read(b, 0, Math.min(b.length, px.remaining())); if (n < 0) return shown ? null : ""; px.put(b, 0, n); }
        px.rewind(); int k = i % two.length; if (two[k] == null) two[k] = Bitmap.createBitmap(w, hh, Bitmap.Config.ARGB_8888); two[k].copyPixelsFromBuffer(px);
        long now = System.currentTimeMillis(); if (next > now) Thread.sleep(next - now); else next = now;
        breathe(); if (stop) return null;
        sink.frame(this, two[k], full, i == 0); shown = true; next += wait; if (!anim) break;
      }
      return shown ? null : "";
    } catch (IOException e) { if (shown || stop) return null; throw e; } finally { p.destroy(); }
  }

  private Bitmap system() throws IOException {
    BitmapFactory.Options o = new BitmapFactory.Options(); o.inJustDecodeBounds = true;
    InputStream i = ctx.getContentResolver().openInputStream(uri); BitmapFactory.decodeStream(i, null, o); i.close();
    if (o.outWidth <= 0) return null;
    o.inSampleSize = 1; while ((long) o.outWidth * o.outHeight / o.inSampleSize / o.inSampleSize > 16000000L || Math.max(o.outWidth, o.outHeight) / o.inSampleSize > 8192) o.inSampleSize *= 2;
    o.inJustDecodeBounds = false; i = ctx.getContentResolver().openInputStream(uri); Bitmap b = BitmapFactory.decodeStream(i, null, o); i.close(); if (b == null) return null;
    int r = 0; try { i = ctx.getContentResolver().openInputStream(uri); int e = ExifInterface.class.getConstructor(InputStream.class).newInstance(i).getAttributeInt(ExifInterface.TAG_ORIENTATION, 1); i.close(); r = e == 6 ? 90 : e == 3 ? 180 : e == 8 ? 270 : 0; } catch (Throwable ignored) { }
    if (r == 0) return b; Matrix m = new Matrix(); m.postRotate(r); return Bitmap.createBitmap(b, 0, 0, b.getWidth(), b.getHeight(), m, true);
  }
}
