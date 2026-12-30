package cz.zeroview;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapShader;
import android.graphics.Canvas;
import android.graphics.Matrix;
import android.graphics.Paint;
import android.graphics.RectF;
import android.graphics.Shader;
import android.graphics.Typeface;
import android.text.TextPaint;
import android.text.TextUtils;
import android.view.GestureDetector;
import android.view.MotionEvent;
import android.view.View;

import java.util.List;

/** Řádek galerie; kreslí se celý najednou, proto je posouvání plynulé i u desítek tisíc fotek. */
final class Row extends View implements Thumbs.Want {
  interface Tap { void photo(List<Folder.Item> l, int at); void album(Library.Album a); void hold(List<Folder.Item> l, int at); boolean picked(Folder.Item i); }
  static final int[] sizes = {0, 0}; // velikosti náhledů: fotky, alba
  private static final int BACK = 0xff18181a, CARD = 0xff26262a, WHITE = 0xfff2f2f4, GREY = 0xff8c8c94, ACCENT = 0xffff7a59;

  private Library.Line line; private List<Folder.Item> photos; private List<Library.Album> albums; private int cols; private Tap tap; private int down = -1; private volatile String[] keys = {};
  private final float dp; private final Paint fill = new Paint(Paint.ANTI_ALIAS_FLAG), img = new Paint(Paint.ANTI_ALIAS_FLAG | Paint.FILTER_BITMAP_FLAG); private final TextPaint text = new TextPaint(Paint.ANTI_ALIAS_FLAG);
  private final RectF box = new RectF(); private final Matrix fit = new Matrix(); private final GestureDetector touch;

  Row(Context c) {
    super(c); Thumbs.of(c).watch(this); dp = getResources().getDisplayMetrics().density;
    touch = new GestureDetector(c, new GestureDetector.SimpleOnGestureListener() {
      @Override public boolean onDown(MotionEvent e) { return line != null && line.head == null; }
      @Override public void onShowPress(MotionEvent e) { down = at(e.getX()); invalidate(); }
      @Override public void onLongPress(MotionEvent e) { int i = at(e.getX()); if (i >= 0 && albums == null) { performHapticFeedback(android.view.HapticFeedbackConstants.LONG_PRESS); tap.hold(photos, i); } }
      @Override public boolean onSingleTapUp(MotionEvent e) { int i = at(e.getX()); if (i >= 0) { if (albums != null) tap.album(albums.get(i)); else tap.photo(photos, i); } return true; }
    }); 
  }
  void set(Library.Line l, List<Folder.Item> p, List<Library.Album> a, int cols, Tap t) {
    line = l; photos = p; albums = a; this.cols = cols; tap = t; down = -1; String[] k = new String[l.head != null ? 0 : l.to - l.from]; for (int i = 0; i < k.length; i++) k[i] = Thumbs.key(item(l.from + i), size()); keys = k;
    setContentDescription(l.head != null ? l.head : a != null ? a.get(l.from).name : null); requestLayout(); invalidate();
  }
  private Folder.Item item(int i) { return albums != null ? albums.get(i).items.get(0) : photos.get(i); }
  private int size() { return sizes[albums != null ? 1 : 0]; }
  private float pad() { return albums != null ? 16 * dp : 0; }
  private float gap() { return albums != null ? 14 * dp : 2 * dp; }
  private float cell(float w) { return (w - 2 * pad() - (cols - 1) * gap()) / cols; }
  private int at(float x) { int i = (int) ((x - pad()) / (cell(getWidth()) + gap())); return x < pad() || i < 0 || i >= line.to - line.from ? -1 : line.from + i; }
  @Override public boolean wants(String k) { for (String x : keys) if (x.equals(k)) return true; return false; }
  @Override public void ready(String k) { if (wants(k)) invalidate(); }

  @Override protected void onMeasure(int w, int h) { int ww = MeasureSpec.getSize(w); setMeasuredDimension(ww, line == null ? 0 : (int) (line.head != null ? 52 * dp : albums != null ? cell(ww) + 62 * dp : cell(ww) + gap())); }
  @Override protected void onDraw(Canvas c) {
    if (line == null) return;
    if (line.head != null) { text.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL)); text.setTextSize(20 * dp); text.setColor(WHITE); c.drawText(line.head, 16 * dp, 35 * dp, text); return; }
    float s = cell(getWidth()), r = albums != null ? 18 * dp : 0;
    for (int i = line.from; i < line.to; i++) {
      float x = pad() + (i - line.from) * (s + gap()); Folder.Item it = item(i); box.set(x, 0, x + s, s); Bitmap b = Thumbs.of(getContext()).get(it, size());
      if (b != null) {
        BitmapShader sh = new BitmapShader(b, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP); float k = Math.max(s / b.getWidth(), s / b.getHeight()); fit.reset(); fit.setScale(k, k); fit.postTranslate(x + (s - b.getWidth() * k) / 2, (s - b.getHeight() * k) / 2); sh.setLocalMatrix(fit); img.setShader(sh); c.drawRoundRect(box, r, r, img);
      } else { fill.setColor(CARD); c.drawRoundRect(box, r, r, fill); if (Thumbs.of(getContext()).broken(it, size())) { text.setTypeface(Typeface.DEFAULT); text.setColor(GREY); text.setTextSize(13 * dp); String e = Folder.ext(it.name).toUpperCase(); c.drawText(e, x + (s - text.measureText(e)) / 2, s / 2 + 5 * dp, text); } }
      if (i == down) { fill.setColor(0x55000000); c.drawRoundRect(box, r, r, fill); }
      if (it.video) film(c, x, s, albums == null ? it.length : 0);
      if (albums == null && tap.picked(it)) mark(c, x, s);
      if (albums != null) {
        Library.Album a = albums.get(i); text.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL)); text.setTextSize(15 * dp); text.setColor(WHITE); c.drawText(TextUtils.ellipsize(a.name, text, s, TextUtils.TruncateAt.END).toString(), x + 2 * dp, s + 22 * dp, text);
        text.setTypeface(Typeface.DEFAULT); text.setTextSize(13 * dp); text.setColor(GREY); c.drawText(Library.count(a.items.size(), a.video), x + 2 * dp, s + 41 * dp, text);
      }
    }
  }
  /** Vybraná fotka: ztmavit, oranžový rámeček a fajfka. */
  private void mark(Canvas c, float x, float s) {
    box.set(x, 0, x + s, s); fill.setColor(0x66000000); c.drawRoundRect(box, 0, 0, fill); fill.setColor(ACCENT); float t = 3 * dp;
    c.drawRect(x, 0, x + s, t, fill); c.drawRect(x, s - t, x + s, s, fill); c.drawRect(x, t, x + t, s - t, fill); c.drawRect(x + s - t, t, x + s, s - t, fill);
    float r = 11 * dp, a = x + s - r - 8 * dp, b = r + 8 * dp; c.drawCircle(a, b, r, fill); fill.setColor(BACK); fill.setStrokeWidth(2.2f * dp); c.drawLine(a - 5 * dp, b, a - 1.5f * dp, b + 4 * dp, fill); c.drawLine(a - 1.5f * dp, b + 4 * dp, a + 5 * dp, b - 4 * dp, fill);
  }
  /** Trojúhelníček a délka v rohu videa. */
  private void film(Canvas c, float x, float s, long ms) {
    long t = ms / 1000; String l = ms <= 0 ? "" : t >= 3600 ? String.format("%d:%02d:%02d", t / 3600, t / 60 % 60, t % 60) : String.format("%d:%02d", t / 60, t % 60); text.setTypeface(Typeface.DEFAULT); text.setTextSize(12 * dp);
    float w = (l.isEmpty() ? 22 : 27) * dp + text.measureText(l), x0 = x + 6 * dp, y0 = s - 26 * dp; box.set(x0, y0, x0 + w, y0 + 20 * dp); fill.setColor(0x99000000); c.drawRoundRect(box, 10 * dp, 10 * dp, fill);
    fill.setColor(WHITE); android.graphics.Path p = new android.graphics.Path(); p.moveTo(x0 + 8 * dp, y0 + 5.5f * dp); p.lineTo(x0 + 16 * dp, y0 + 10 * dp); p.lineTo(x0 + 8 * dp, y0 + 14.5f * dp); p.close(); c.drawPath(p, fill); text.setColor(WHITE); c.drawText(l, x0 + 20 * dp, y0 + 14.5f * dp, text);
  }
  @Override public boolean onTouchEvent(MotionEvent e) { boolean r = touch.onTouchEvent(e); int a = e.getActionMasked(); if ((a == MotionEvent.ACTION_UP || a == MotionEvent.ACTION_CANCEL) && down >= 0) { down = -1; invalidate(); } return r; }
}
