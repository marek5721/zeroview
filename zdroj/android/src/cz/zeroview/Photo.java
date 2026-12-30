package cz.zeroview;

import android.animation.Animator;
import android.animation.AnimatorListenerAdapter;
import android.animation.ValueAnimator;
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
import android.view.animation.DecelerateInterpolator;

/** Obrázek přes celou plochu: dva prsty nebo kolečko přibližují, tažení posouvá, přejetí přepne na další. */
final class Photo extends View {
  interface Swipe { void step(int dir); void tap(); Side side(int dir); void back(); }
  /** Sousední fotka: obrázek (může ještě chybět) a kolikrát je skutečná fotka větší. */
  static final class Side { Bitmap b; float cap = 1; }
  private Bitmap bmp; private float cap = 1, full = 1, zoom = 0, cx, cy; // zoom 0 = celý obrázek
  private String note; private Swipe swipe; private boolean scaled, thumb;
  private float off, speed, pull, fall; private boolean sliding, pulling; private ValueAnimator run; // posun při přejíždění
  private final Paint paint = new Paint(Paint.FILTER_BITMAP_FLAG | Paint.DITHER_FLAG); private final TextPaint text = new TextPaint(Paint.ANTI_ALIAS_FLAG); private final RectF to = new RectF();
  private final ScaleGestureDetector pinch; private final GestureDetector touch; private final float dp;

  Photo(Context c, Swipe s) {
    super(c); swipe = s; dp = getResources().getDisplayMetrics().density; setFocusable(true); setFocusableInTouchMode(true); setBackgroundColor(0xff18181a);
    text.setColor(0xffe8e8ea); text.setTextSize(18 * getResources().getDisplayMetrics().scaledDensity);
    pinch = new ScaleGestureDetector(c, new ScaleGestureDetector.SimpleOnScaleGestureListener() {
      @Override public boolean onScaleBegin(ScaleGestureDetector d) { scaled = true; if (sliding) { sliding = false; settle(0, 0); } if (pulling) { pulling = false; lift(); } return bmp != null; }
      @Override public boolean onScale(ScaleGestureDetector d) { by(d.getScaleFactor(), d.getFocusX(), d.getFocusY()); return true; }
    });
    touch = new GestureDetector(c, new GestureDetector.SimpleOnGestureListener() {
      @Override public boolean onDown(MotionEvent e) { return true; }
      @Override public boolean onSingleTapConfirmed(MotionEvent e) { swipe.tap(); return true; }
      @Override public boolean onDoubleTap(MotionEvent e) { if (bmp == null) return true; if (zoom > 0) { zoom = 0; invalidate(); } else by(2.5f, e.getX(), e.getY()); return true; }
      @Override public boolean onScroll(MotionEvent a, MotionEvent b, float dx, float dy) { if (zoom > 0 && bmp != null) { cx += dx / zoom; cy += dy / zoom; keep(); invalidate(); return true; }
        if (scaled || a == null || b.getPointerCount() > 1) return true;
        if (pulling) { pull = Math.max(0, pull - dy); invalidate(); return true; }
        if (!sliding) { float x = Math.abs(b.getX() - a.getX()), y = b.getY() - a.getY(); if (x <= Math.abs(y)) { if (y > 1.3f * x) { pulling = true; pull = Math.max(0, -dy); invalidate(); } return true; } sliding = true; getParent().requestDisallowInterceptTouchEvent(true); }
        float w = getWidth() + gap(); off = Math.max(-w, Math.min(w, off - (swipe.side(off - dx < 0 ? 1 : -1) == null ? dx * 0.35f : dx))); invalidate(); return true; }
      @Override public boolean onFling(MotionEvent a, MotionEvent b, float vx, float vy) {
        speed = vx; fall = vy; return true;
      }
    });
  }
  // ---- přejíždění: fotka jede za prstem, po puštění doklouže nebo se vrátí
  private float gap() { return 16 * dp; }
  private void release(boolean cancel) {
    sliding = false; int dir = off < 0 ? 1 : -1; boolean flick = Math.abs(speed) > 350 * dp && speed * off > 0, against = Math.abs(speed) > 350 * dp && speed * off < 0; float need = getWidth() * 0.28f; if (cancel || off == 0) { settle(0, 0); return; }
    if (swipe.side(dir) == null) { boolean want = Math.abs(off) > 24 * dp; settle(0, 0); if (want) swipe.step(dir); return; }
    settle(flick || !against && Math.abs(off) > need ? dir : 0, speed);
  }
  /** Stažení dolů: dost daleko nebo rychle = zpět, jinak se fotka vrátí. */
  private void drop(boolean cancel) { pulling = false; if (!cancel && (fall > 700 * dp && pull > 24 * dp || fall > -350 * dp && pull > Math.min(140 * dp, getHeight() * 0.2f))) swipe.back(); else lift(); }
  private void lift() {
    if (run != null) run.cancel(); if (pull < 1) { pull = 0; invalidate(); return; } ValueAnimator a = ValueAnimator.ofFloat(pull, 0); a.setDuration(180); a.setInterpolator(new DecelerateInterpolator(1.8f)); run = a;
    a.addUpdateListener(new ValueAnimator.AnimatorUpdateListener() { @Override public void onAnimationUpdate(ValueAnimator x) { pull = (Float) x.getAnimatedValue(); invalidate(); } });
    a.addListener(new AnimatorListenerAdapter() { private boolean stopped; @Override public void onAnimationCancel(Animator x) { stopped = true; } @Override public void onAnimationEnd(Animator x) { if (!stopped) { run = null; pull = 0; invalidate(); } } }); a.start();
  }
  /** Přepnutí s posunem, i bez prstu (šipky na klávesnici). */
  void go(int dir) { finish(); if (swipe.side(dir) == null || getWidth() == 0) { swipe.step(dir); return; } zoom = 0; settle(dir, 0); }
  private void finish() { if (run != null) run.end(); }
  private void settle(final int dir, float v) {
    float to = dir == 0 ? 0 : -dir * (getWidth() + gap()), way = Math.abs(to - off); if (run != null) run.cancel(); if (way < 1 && dir == 0) { off = 0; invalidate(); return; }
    long ms = (long) Math.max(110, Math.min(260, Math.abs(v) > 1 ? way / Math.abs(v) * 2200 : 260)); // rychlé švihnutí = rychlejší doklouznutí
    final ValueAnimator a = ValueAnimator.ofFloat(off, to); a.setDuration(ms); a.setInterpolator(new DecelerateInterpolator(1.8f)); run = a;
    a.addUpdateListener(new ValueAnimator.AnimatorUpdateListener() { @Override public void onAnimationUpdate(ValueAnimator x) { off = (Float) x.getAnimatedValue(); invalidate(); } });
    a.addListener(new AnimatorListenerAdapter() { private boolean stopped; @Override public void onAnimationCancel(Animator x) { stopped = true; } @Override public void onAnimationEnd(Animator x) { if (stopped) return; run = null; off = 0; if (dir != 0) swipe.step(dir); invalidate(); } });
    a.start();
  }
  /** Další fotka ještě nemá ani náhled: radši nic než ta předchozí. */
  void blank() { bmp = null; note = null; thumb = false; invalidate(); }
  void show(Bitmap b, float full, boolean first) {
    if (first && thumb && bmp != null && zoom > 0) { float r = (float) b.getWidth() / bmp.getWidth(); bmp = b; this.full = full; cap = 1; thumb = false; zoom /= r; cx *= r; cy *= r; keep(); invalidate(); return; } // přiblížil si už náhled → jen ho zaostřit
    thumb = false; bmp = b; this.full = full; cap = 1; note = null; if (first) { zoom = 0; cx = b.getWidth() / 2f; cy = b.getHeight() / 2f; } invalidate(); }
  /** Malý náhled ze seznamu, než se načte celá fotka; real = delší strana skutečné fotky. */
  void preview(Bitmap b, int real) { show(b, 1, true); cap = real > 0 ? Math.max(1f, (float) real / Math.max(b.getWidth(), b.getHeight())) : 100; thumb = true; invalidate(); }
  void say(String s) { bmp = null; note = s; invalidate(); }

  /** Celý obrázek na obrazovku; malé se zvětší nejvýš na velikost v bodech displeje. */
  private float fit() { return fit(bmp, cap); }
  private float fit(Bitmap b, float cap) { return Math.min(Math.min((float) getWidth() / b.getWidth(), (float) getHeight() / b.getHeight()), Math.max(1, dp) * cap); }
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
      float z = (zoom > 0 ? zoom : fit()) * (1 - 0.35f * Math.min(1, pull / getHeight())), l = getWidth() / 2f - cx * z + off, t = getHeight() / 2f - cy * z + pull;
      to.set(l, t, l + bmp.getWidth() * z, t + bmp.getHeight() * z); c.drawBitmap(bmp, null, to, paint);
    } else if (note != null) {
      StaticLayout s = new StaticLayout(note, text, Math.max(1, (int) (getWidth() - 48 * dp)), Layout.Alignment.ALIGN_CENTER, 1.2f, 0, false);
      c.save(); c.translate(24 * dp + off, (getHeight() - s.getHeight()) / 2f + pull); s.draw(c); c.restore();
    }
    if (off != 0) { // soused přijíždí z boku
      int d = off < 0 ? 1 : -1; Side n = swipe.side(d); if (n == null || n.b == null) return; float z = fit(n.b, n.cap), w = n.b.getWidth() * z, h = n.b.getHeight() * z, x = off + d * (getWidth() + gap()) + (getWidth() - w) / 2, y = (getHeight() - h) / 2;
      to.set(x, y, x + w, y + h); c.drawBitmap(n.b, null, to, paint);
    }
  }
  @Override public boolean onTouchEvent(MotionEvent e) {
    int a = e.getActionMasked(); if (a == MotionEvent.ACTION_DOWN) { finish(); scaled = false; speed = 0; fall = 0; } // nový dotek dokončí předchozí posun hned
    pinch.onTouchEvent(e); if (!pinch.isInProgress()) touch.onTouchEvent(e); if (sliding && (a == MotionEvent.ACTION_UP || a == MotionEvent.ACTION_CANCEL)) release(a == MotionEvent.ACTION_CANCEL); if (pulling && (a == MotionEvent.ACTION_UP || a == MotionEvent.ACTION_CANCEL)) drop(a == MotionEvent.ACTION_CANCEL); return true;
  }
  @Override protected void onDetachedFromWindow() { if (run != null) run.cancel(); super.onDetachedFromWindow(); }
  @Override public boolean onGenericMotionEvent(MotionEvent e) {
    if (e.getActionMasked() == MotionEvent.ACTION_SCROLL) { by((float) Math.pow(1.25, e.getAxisValue(MotionEvent.AXIS_VSCROLL)), e.getX(), e.getY()); return true; } return super.onGenericMotionEvent(e);
  }
  @Override public boolean onKeyDown(int k, KeyEvent e) {
    if (k == KeyEvent.KEYCODE_DPAD_RIGHT) { go(1); return true; } if (k == KeyEvent.KEYCODE_DPAD_LEFT) { go(-1); return true; } return super.onKeyDown(k, e);
  }
}
