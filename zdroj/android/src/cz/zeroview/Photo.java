package cz.zeroview;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.RectF;
import android.text.Layout;
import android.text.StaticLayout;
import android.text.TextPaint;
import android.view.GestureDetector;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.ScaleGestureDetector;
import android.view.View;

/** Obrázek přes celou plochu: dva prsty nebo kolečko přibližují, tažení posouvá, přejetí přepne na další. */
final class Photo extends View {
  interface Swipe { void step(int dir); void tap(); }
  private Bitmap bmp; private float cap = 1, full = 1, zoom = 0, cx, cy; // zoom 0 = celý obrázek
  private String note; private Swipe swipe; private boolean scaled;
  private final Paint paint = new Paint(Paint.FILTER_BITMAP_FLAG | Paint.DITHER_FLAG); private final TextPaint text = new TextPaint(Paint.ANTI_ALIAS_FLAG); private final RectF to = new RectF();
  private final ScaleGestureDetector pinch; private final GestureDetector touch; private final float dp;

  Photo(Context c, Swipe s) {
    super(c); swipe = s; dp = getResources().getDisplayMetrics().density; setFocusable(true); setFocusableInTouchMode(true); setBackgroundColor(0xff18181a);
    text.setColor(0xffe8e8ea); text.setTextSize(18 * getResources().getDisplayMetrics().scaledDensity);
    pinch = new ScaleGestureDetector(c, new ScaleGestureDetector.SimpleOnScaleGestureListener() {
      @Override public boolean onScaleBegin(ScaleGestureDetector d) { scaled = true; return bmp != null; }
      @Override public boolean onScale(ScaleGestureDetector d) { by(d.getScaleFactor(), d.getFocusX(), d.getFocusY()); return true; }
    });
    touch = new GestureDetector(c, new GestureDetector.SimpleOnGestureListener() {
      @Override public boolean onDown(MotionEvent e) { return true; }
      @Override public boolean onSingleTapConfirmed(MotionEvent e) { swipe.tap(); return true; }
      @Override public boolean onDoubleTap(MotionEvent e) { if (bmp == null) return true; if (zoom > 0) { zoom = 0; invalidate(); } else by(2.5f, e.getX(), e.getY()); return true; }
      @Override public boolean onScroll(MotionEvent a, MotionEvent b, float dx, float dy) { if (zoom > 0 && bmp != null) { cx += dx / zoom; cy += dy / zoom; keep(); invalidate(); } return true; }
      @Override public boolean onFling(MotionEvent a, MotionEvent b, float vx, float vy) {
        if (a == null || b == null || zoom > 0 || scaled) return false; float d = b.getX() - a.getX();
        if (Math.abs(d) > 48 * dp && Math.abs(d) > 1.5f * Math.abs(b.getY() - a.getY())) { swipe.step(d < 0 ? 1 : -1); return true; } return false;
      }
    });
  }
  void show(Bitmap b, float full, boolean first) { bmp = b; this.full = full; cap = 1; note = null; if (first) { zoom = 0; cx = b.getWidth() / 2f; cy = b.getHeight() / 2f; } invalidate(); }
  /** Malý náhled ze seznamu, než se načte celá fotka; real = delší strana skutečné fotky. */
  void preview(Bitmap b, int real) { show(b, 1, true); cap = real > 0 ? Math.max(1f, (float) real / Math.max(b.getWidth(), b.getHeight())) : 100; invalidate(); }
  void say(String s) { bmp = null; note = s; invalidate(); }

  /** Celý obrázek na obrazovku; malé se zvětší nejvýš na velikost v bodech displeje. */
  private float fit() { return Math.min(Math.min((float) getWidth() / bmp.getWidth(), (float) getHeight() / bmp.getHeight()), Math.max(1, dp) * cap); }
  private void by(float k, float x, float y) {
    if (bmp == null || getWidth() == 0) return; float f = fit(), z = zoom > 0 ? zoom : f, n = Math.min(z * k, Math.max(f * 8, 12 * full));
    float ax = cx + (x - getWidth() / 2f) / z, ay = cy + (y - getHeight() / 2f) / z;
    if (n <= f * 1.001f) { zoom = 0; cx = bmp.getWidth() / 2f; cy = bmp.getHeight() / 2f; } else { zoom = n; cx = ax - (x - getWidth() / 2f) / n; cy = ay - (y - getHeight() / 2f) / n; keep(); } invalidate();
  }
  private static float side(float c, float len, float view) { float half = view / 2; return len <= view ? len / 2 : Math.max(half, Math.min(len - half, c)); }
  private void keep() { cx = side(cx, bmp.getWidth(), getWidth() / zoom); cy = side(cy, bmp.getHeight(), getHeight() / zoom); }

  @Override protected void onSizeChanged(int w, int h, int ow, int oh) { if (bmp != null) { if (zoom > 0 && zoom <= fit()) zoom = 0; if (zoom > 0) keep(); else { cx = bmp.getWidth() / 2f; cy = bmp.getHeight() / 2f; } } }
  @Override protected void onDraw(Canvas c) {
    if (bmp != null) {
      float z = zoom > 0 ? zoom : fit(), l = getWidth() / 2f - cx * z, t = getHeight() / 2f - cy * z;
      to.set(l, t, l + bmp.getWidth() * z, t + bmp.getHeight() * z); c.drawBitmap(bmp, null, to, paint);
    } else if (note != null) {
      StaticLayout s = new StaticLayout(note, text, Math.max(1, (int) (getWidth() - 48 * dp)), Layout.Alignment.ALIGN_CENTER, 1.2f, 0, false);
      c.save(); c.translate(24 * dp, (getHeight() - s.getHeight()) / 2f); s.draw(c); c.restore();
    }
  }
  @Override public boolean onTouchEvent(MotionEvent e) { if (e.getActionMasked() == MotionEvent.ACTION_DOWN) scaled = false; pinch.onTouchEvent(e); if (!pinch.isInProgress()) touch.onTouchEvent(e); return true; }
  @Override public boolean onGenericMotionEvent(MotionEvent e) {
    if (e.getActionMasked() == MotionEvent.ACTION_SCROLL) { by((float) Math.pow(1.25, e.getAxisValue(MotionEvent.AXIS_VSCROLL)), e.getX(), e.getY()); return true; } return super.onGenericMotionEvent(e);
  }
  @Override public boolean onKeyDown(int k, KeyEvent e) {
    if (k == KeyEvent.KEYCODE_DPAD_RIGHT) { swipe.step(1); return true; } if (k == KeyEvent.KEYCODE_DPAD_LEFT) { swipe.step(-1); return true; } return super.onKeyDown(k, e);
  }
}
