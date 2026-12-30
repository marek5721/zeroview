package cz.zeroview;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.view.View;

/** Ozubené kolečko, nakreslené vlastními čarami. */
final class Gear extends View {
  private final Paint p = new Paint(Paint.ANTI_ALIAS_FLAG); private final Path path = new Path(); private final float dp;
  Gear(Context c) { super(c); dp = getResources().getDisplayMetrics().density; setContentDescription("Nastavení"); p.setColor(0xfff2f2f4); p.setStyle(Paint.Style.STROKE); p.setStrokeWidth(2 * dp); p.setStrokeJoin(Paint.Join.ROUND); }
  @Override protected void onDraw(Canvas c) {
    float x = getWidth() / 2f, y = getHeight() / 2f, out = 11 * dp, in = 8 * dp; path.reset(); int teeth = 8; double step = 2 * Math.PI / teeth;
    for (int i = 0; i < teeth; i++) { double a = i * step - Math.PI / 2; float[] r = {in, out, out, in}; double[] w = {-0.30, -0.18, 0.18, 0.30}; for (int k = 0; k < 4; k++) { float px = x + (float) Math.cos(a + w[k] * step) * r[k], py = y + (float) Math.sin(a + w[k] * step) * r[k]; if (i == 0 && k == 0) path.moveTo(px, py); else path.lineTo(px, py); } }
    path.close(); c.drawPath(path, p); c.drawCircle(x, y, 3.4f * dp, p);
  }
}
