package cz.zeroview;

import android.app.ActivityManager;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Bitmap;
import android.net.Uri;
import android.os.Bundle;
import android.view.Gravity;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.Toast;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/** Prohlížeč jedné fotky; seznam ostatních dostane z galerie, nebo si najde složku sám. */
public final class Main extends Base implements Decoder.Sink, Photo.Swipe, Thumbs.Want {
  static List<Folder.Item> given; static int givenAt; static long last = -1;

  private Photo view; private Decoder dec; private Uri uri; private List<Folder.Item> list; private int at, wanted; private LinearLayout bar;
  private Decoder ahead; private Uri aheadUri; private Bitmap aheadBmp; private float aheadFull; // další fotka připravená dopředu

  @Override protected void onCreate(Bundle b) {
    super.onCreate(b); if (Row.sizes[0] == 0) Row.sizes[0] = 270; Thumbs.of(this).watch(this); view = new Photo(this, this); FrameLayout f = new FrameLayout(this); f.addView(view, new FrameLayout.LayoutParams(-1, -1));
    bar = actions(new Runnable() { @Override public void run() { send(); } }, new Runnable() { @Override public void run() { if (known()) delete(Collections.singletonList(list.get(at))); } }); bar.setVisibility(View.GONE);
    FrameLayout.LayoutParams p = new FrameLayout.LayoutParams(-2, -2, Gravity.BOTTOM | Gravity.CENTER_HORIZONTAL); p.bottomMargin = (int) (24 * getResources().getDisplayMetrics().density); f.addView(bar, p); setContentView(f); view.requestFocus();
    if (b != null && b.getParcelable("u") != null) open((Uri) b.getParcelable("u"), null); else take(getIntent());
  }
  @Override protected void onSaveInstanceState(Bundle b) { super.onSaveInstanceState(b); b.putParcelable("u", uri); }
  @Override protected void onNewIntent(Intent i) { super.onNewIntent(i); setIntent(i); take(i); }
  private void take(Intent i) {
    Uri u = i.getData(); if (u == null && Intent.ACTION_SEND.equals(i.getAction())) u = (Uri) i.getParcelableExtra(Intent.EXTRA_STREAM);
    if (i.getBooleanExtra("galerie", false) && given != null && givenAt < given.size()) { list = new ArrayList<Folder.Item>(given); at = givenAt; given = null; open(list.get(at)); }
    else if (u != null) { list = null; searched = false; near = new String[0]; open(u, null); } else if (uri == null) finish();
  }
  static void view(Base from, List<Folder.Item> l, int at) { given = l; givenAt = at; from.startActivity(new Intent(from, Main.class).setData(l.get(at).uri()).putExtra("galerie", true)); }

  private void open(Folder.Item i) {
    last = i.id; Uri u = i.uri();
    if (ahead != null && u.equals(aheadUri) && aheadBmp != null) { // už je připravená
      if (dec != null) dec.end(); dec = ahead; uri = u; Bitmap b = aheadBmp; float f = aheadFull; ahead = null; aheadBmp = null; view.show(b, f, true); dec.pause(false); prepare(); around(); return;
    }
    Bitmap t = Thumbs.of(this).peek(i); if (t != null) view.preview(t, Math.max(i.w, i.h)); else view.blank();
    open(u, i.name); around();
  }
  private void open(Uri u, String name) {
    drop(); uri = u; if (dec != null) dec.end(); dec = new Decoder(this, u, Folder.ext(name != null ? name : Folder.name(this, u)), this); dec.start();
  }
  private void drop() { if (ahead != null) ahead.end(); ahead = null; aheadBmp = null; aheadUri = null; }
  private int dir;
  /** Další fotku ve směru listování načte předem, ale jen když uživatel opravdu listuje. */
  private void prepare() {
    if (dir == 0 || list == null || list.size() < 2 || ((ActivityManager) getSystemService(ACTIVITY_SERVICE)).isLowRamDevice()) return;
    Folder.Item n = list.get((at + dir + list.size()) % list.size()); if (n.uri().equals(aheadUri) && ahead != null) return;
    drop(); aheadUri = n.uri(); ahead = new Decoder(this, aheadUri, Folder.ext(n.name), this); ahead.start();
  }
  @Override public void frame(final Decoder d, final Bitmap b, final float full, final boolean first) { runOnUiThread(new Runnable() { @Override public void run() {
    if (d == dec) { view.show(b, full, first); if (first) { later(); prepare(); search(); } }
    else if (d == ahead && first) { d.pause(true); b.prepareToDraw(); aheadBmp = b; aheadFull = full; }
  } }); }
  @Override public void failed(final Decoder d, final String t) { runOnUiThread(new Runnable() { @Override public void run() { if (d == dec) view.say(t); else if (d == ahead) drop(); } }); }

  // ---- sousedé pro přejíždění
  private volatile String[] near = {}; private final Photo.Side side = new Photo.Side(); private boolean searched;
  private Folder.Item next(int way) { return list == null || list.size() < 2 ? null : list.get((at + way + list.size()) % list.size()); }
  @Override public Photo.Side side(int way) {
    Folder.Item n = next(way); if (n == null) return null; side.b = null; side.cap = 1;
    if (aheadBmp != null && n.uri().equals(aheadUri)) side.b = aheadBmp; else { Bitmap t = Thumbs.of(this).peek(n); if (t != null) { side.b = t; int m = Math.max(n.w, n.h); side.cap = m > 0 ? Math.max(1f, (float) m / Math.max(t.getWidth(), t.getHeight())) : 100; } }
    return side;
  }
  /** Náhledy obou sousedů připravit hned, ať je při přejetí co ukázat. */
  private void around() {
    Folder.Item a = next(1), b = next(-1); if (a == null) return; int s = Row.sizes[0]; near = new String[]{Thumbs.key(a, s), Thumbs.key(b, s)};
    if (Thumbs.of(this).peek(b) == null) Thumbs.of(this).get(b, s); if (Thumbs.of(this).peek(a) == null) Thumbs.of(this).get(a, s);
  }
  @Override public boolean wants(String k) { for (String x : near) if (x.equals(k)) return true; return false; }
  @Override public void ready(String k) { if (wants(k)) view.invalidate(); }
  /** Fotka otevřená odjinud: složku najít na pozadí, jakmile je fotka vidět. */
  private void search() {
    if (list != null || searched || !allowed()) return; searched = true; final Uri u = uri;
    new Thread() { @Override public void run() { try { final int[] i = {0}; final List<Folder.Item> l = Folder.list(getApplicationContext(), u, i); runOnUiThread(new Runnable() { @Override public void run() { if (list == null && u.equals(uri) && !l.isEmpty()) { list = l; at = i[0]; around(); } } }); } catch (Exception ignored) { } } }.start();
  }

  // ---- klepnutí ukáže Sdílet a Smazat
  /** Je to fotka ze seznamu v telefonu? Jen takovou jde smazat. */
  private boolean known() { return list != null && at < list.size() && list.get(at).uri().equals(uri); }
  /** Stažení fotky dolů dělá přesně to, co tlačítko Zpět. */
  @Override public void back() { onBackPressed(); }
  @Override public void tap() {
    // mazat jen to, co je přesně určené číslem v seznamu telefonu; podle jména by to mohla být jiná fotka
    if (uri == null) return; if (bar.getVisibility() == View.VISIBLE) { bar.setVisibility(View.GONE); return; }
    if ("media".equals(uri.getAuthority()) && !known() && allowed()) try {
      if (list == null) { int[] i = {-1}; List<Folder.Item> l = Folder.list(this, uri, i); if (i[0] >= 0) { list = l; at = i[0]; around(); } }
      if (list != null && android.content.ContentUris.parseId(uri) == list.get(at).id) uri = list.get(at).uri();
    } catch (Exception ignored) { }
    bar.getChildAt(1).setVisibility(known() ? View.VISIBLE : View.GONE); bar.setVisibility(View.VISIBLE);
  }
  private void send() { if (known()) share(Collections.singletonList(list.get(at))); else { ArrayList<Uri> l = new ArrayList<Uri>(); l.add(uri); share(l, "image/*"); } }
  @Override void gone(List<Folder.Item> l) {
    if (l.isEmpty() || list == null) return; Folder.Item was = known() ? list.get(at) : null; java.util.HashSet<String> k = new java.util.HashSet<String>(); for (Folder.Item i : l) k.add(i.key());
    boolean current = was != null && k.contains(was.key()); int before = 0; ArrayList<Folder.Item> left = new ArrayList<Folder.Item>(); for (int i = 0; i < list.size(); i++) if (!k.contains(list.get(i).key())) left.add(list.get(i)); else if (i < at) before++;
    list = left; at -= before; drop(); if (!current) return; if (left.isEmpty()) { last = -1; finish(); return; } at = Math.min(at, left.size() - 1); open(left.get(at));
  }

  // ---- další obrázek
  @Override public void step(int way) {
    if (uri == null) return;
    if (list == null) {
      if (!allowed()) { wanted = way; requestPermissions(need(), 2); return; }
      int[] i = {0}; try { list = Folder.list(this, uri, i); } catch (Exception e) { list = null; } at = i[0];
    }
    if (list == null || list.size() < 2) { if (list != null && list.isEmpty()) list = null; Toast.makeText(this, "Není tu další obrázek.", Toast.LENGTH_SHORT).show(); return; }
    dir = way; at = (at + way + list.size()) % list.size(); open(list.get(at));
  }
  @Override public void onRequestPermissionsResult(int q, String[] p, int[] r) {
    super.onRequestPermissionsResult(q, p, r); if (q != 2) return; if (r.length > 0 && r[0] == PackageManager.PERMISSION_GRANTED) step(wanted); else Toast.makeText(this, "Bez přístupu k obrázkům nejde přepínat na další.", Toast.LENGTH_LONG).show();
  }
  @Override protected void onStart() { super.onStart(); if (dec != null) dec.pause(false); }
  @Override protected void onStop() { super.onStop(); if (dec != null) dec.pause(true); }
  @Override protected void onDestroy() { if (dec != null) dec.end(); drop(); super.onDestroy(); }
}
