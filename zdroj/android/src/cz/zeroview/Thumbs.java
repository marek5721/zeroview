package cz.zeroview;

import android.content.ContentResolver;
import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Matrix;
import android.os.Handler;
import android.os.Looper;
import android.os.Process;
import android.provider.MediaStore;
import android.util.LruCache;

import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Comparator;
import java.util.HashSet;
import java.util.Set;

/** Náhledy: nejdřív ty, které jsou právě vidět; to, co mezitím odjelo z obrazovky, se vůbec nečte. */
final class Thumbs {
  interface Want { boolean wants(String key); void ready(String key); }
  private static final class Job { Folder.Item i; int size; String key; }
  private static final long DISK = 48L << 20; // na disku nejvýš 48 MB, nejstarší se mažou
  private static Thumbs one;
  static synchronized Thumbs of(Context c) { if (one == null) one = new Thumbs(c.getApplicationContext()); return one; }

  private final Context ctx; private final File dir; private final Handler ui = new Handler(Looper.getMainLooper());
  private final ArrayList<Job> jobs = new ArrayList<Job>(); private final Set<String> busy = new HashSet<String>(), bad = Collections.synchronizedSet(new HashSet<String>());
  private final LruCache<String, Bitmap> mem = new LruCache<String, Bitmap>((int) Math.min(96L << 20, Runtime.getRuntime().maxMemory() / 4)) { @Override protected int sizeOf(String k, Bitmap b) { return b.getByteCount(); } };
  private final Object heavy = new Object();

  private Thumbs(Context c) {
    ctx = c; dir = new File(c.getCacheDir(), "nahledy"); dir.mkdirs(); int n = Math.max(2, Math.min(6, Runtime.getRuntime().availableProcessors() - 2));
    for (int k = 0; k < n; k++) { Thread t = new Thread("nahledy") { @Override public void run() { Process.setThreadPriority(Process.THREAD_PRIORITY_BACKGROUND + 2); work(); } }; t.setDaemon(true); t.start(); }
    Thread t = new Thread() { @Override public void run() { tidy(); } }; t.setDaemon(true); t.start();
  }
  /** Řádky na obrazovce; hotový náhled se ohlásí všem, řádek si ho vezme, jen když ho pořád potřebuje. */
  private final Set<Want> rows = Collections.newSetFromMap(new java.util.WeakHashMap<Want, Boolean>());
  void watch(Want w) { synchronized (rows) { rows.add(w); } }
  private ArrayList<Want> all() { synchronized (rows) { return new ArrayList<Want>(rows); } }
  private boolean wanted(String k) { for (Want w : all()) if (w.wants(k)) return true; return false; }
  static String key(Folder.Item i, int size) { return (i.video ? "v" : "f") + i.id + "-" + i.time + "-" + size; }
  /** Hotový náhled, nebo null a mezitím se začne chystat. */
  Bitmap get(Folder.Item i, int size) {
    String k = key(i, size); Bitmap b = mem.get(k); if (b != null || bad.contains(k)) return b;
    synchronized (jobs) {
      for (int n = jobs.size() - 1; n >= 0; n--) if (jobs.get(n).key.equals(k)) return null;
      Job j = new Job(); j.i = i; j.size = size; j.key = k; jobs.add(j); if (jobs.size() > 200) jobs.remove(0); jobs.notify();
    } return null;
  }
  Bitmap peek(Folder.Item i) { for (int s : Row.sizes) { Bitmap b = s == 0 ? null : mem.get(key(i, s)); if (b != null) return b; } return null; }
  boolean broken(Folder.Item i, int size) { return bad.contains(key(i, size)); }

  private void work() {
    while (true) {
      final Job j;
      synchronized (jobs) { while (jobs.isEmpty()) try { jobs.wait(); } catch (InterruptedException e) { return; } j = jobs.remove(jobs.size() - 1); if (!busy.add(j.key)) continue; }
      try {
        if (wanted(j.key) && mem.get(j.key) == null) { Bitmap b = null; try { b = load(j); } catch (Throwable ignored) { } if (b != null) mem.put(j.key, b); else bad.add(j.key); }
      } finally { synchronized (jobs) { busy.remove(j.key); } }
      ui.post(new Runnable() { @Override public void run() { for (Want w : all()) w.ready(j.key); } });
    }
  }
  private Bitmap load(Job j) throws Exception {
    File f = new File(dir, j.key + ".jpg");
    if (f.exists()) { Bitmap b = BitmapFactory.decodeFile(f.getPath()); if (b != null) return b; }
    Bitmap b = make(j.i, j.size); if (b == null) return null;
    File part = new File(dir, j.key + ".part"); FileOutputStream o = new FileOutputStream(part); try { b.compress(Bitmap.CompressFormat.JPEG, 84, o); } finally { o.close(); } if (!part.renameTo(f)) part.delete(); return b;
  }
  @SuppressWarnings("deprecation") private Bitmap make(Folder.Item i, int size) throws Exception {
    ContentResolver r = ctx.getContentResolver(); if (i.video) return fit(MediaStore.Video.Thumbnails.getThumbnail(r, i.id, MediaStore.Video.Thumbnails.MINI_KIND, null), size, 0);
    BitmapFactory.Options o = new BitmapFactory.Options(); o.inJustDecodeBounds = true; InputStream s = r.openInputStream(i.uri()); if (s == null) return null; try { BitmapFactory.decodeStream(s, null, o); } finally { s.close(); }
    if (o.outWidth > 0 && o.outHeight > 0) {
      o.inJustDecodeBounds = false; o.inSampleSize = sample(o.outWidth, o.outHeight, size); s = r.openInputStream(i.uri()); Bitmap b; try { b = BitmapFactory.decodeStream(s, null, o); } finally { s.close(); }
      if (b != null) return fit(b, size, "image/jpeg".equals(i.mime) ? i.turn : 0); // HEIC si Android otočí sám
    }
    synchronized (heavy) { // co Android nezná, přečte náš pomocník – po jednom, ať telefon nebrzdí
      final Bitmap[] got = {null}; Decoder d = new Decoder(ctx, i.uri(), Folder.ext(i.name), new Decoder.Sink() { @Override public void frame(Decoder d, Bitmap b, float full, boolean first) { if (first) got[0] = b.copy(Bitmap.Config.ARGB_8888, false); d.end(); } @Override public void failed(Decoder d, String t) { } });
      d.small(size * 2); d.start(); d.join(20000); d.end(); return got[0] == null ? null : fit(got[0], size, 0);
    }
  }
  static int sample(int w, int h, int size) { int s = 1; while (Math.min(w, h) / (s * 2) >= size || Math.max(w, h) / s > 4096) s *= 2; return s; }
  /** Kratší strana na danou velikost a otočení; dlouhá panoramata ořízne na střed. */
  private static Bitmap fit(Bitmap b, int size, int turn) {
    if (b == null) return null; int w = b.getWidth(), h = b.getHeight(), m = Math.min(w, h), x = 0, y = 0;
    if (w > m * 3) { x = (w - m * 3) / 2; w = m * 3; } if (h > m * 3) { y = (h - m * 3) / 2; h = m * 3; }
    float k = Math.min(1, (float) size / m); if (k == 1 && turn == 0 && x == 0 && y == 0) return b;
    Matrix t = new Matrix(); t.postScale(k, k); if (turn != 0) t.postRotate(turn); return Bitmap.createBitmap(b, x, y, w, h, t, true);
  }
  private void tidy() {
    File[] l = dir.listFiles(); if (l == null) return; long sum = 0; final long[] t = new long[l.length]; Integer[] n = new Integer[l.length];
    for (int i = 0; i < l.length; i++) { t[i] = l[i].lastModified(); n[i] = i; sum += l[i].length(); } if (sum < DISK) return;
    Arrays.sort(n, new Comparator<Integer>() { @Override public int compare(Integer a, Integer b) { return Long.compare(t[a], t[b]); } });
    for (Integer i : n) { if (sum < DISK * 3 / 4) break; sum -= l[i].length(); l[i].delete(); }
  }
}
