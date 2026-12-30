package cz.zeroview;

import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.graphics.Typeface;
import android.net.Uri;
import android.os.Bundle;
import android.provider.Settings;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.BaseAdapter;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ListView;
import android.widget.SectionIndexer;
import android.widget.TextView;
import android.widget.Toast;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;

/** Galerie: všechny fotky po měsících, alba a obsah alba. */
public final class Gallery extends Base implements Row.Tap {
  private static final int WHITE = 0xfff2f2f4, GREY = 0xff8c8c94, ACCENT = 0xffff7a59;
  private float dp; private Library lib; private boolean reading, again; private int tab; private Library.Album album; private long wantAlbum;
  private LinearLayout top, bar, empty, acts; private final LinkedHashMap<String, Folder.Item> picked = new LinkedHashMap<String, Folder.Item>(); private TextView title, sub, back, tPhotos, tAlbums, note, button; private Gear gear; private final ListView[] lists = new ListView[3]; private final Lines[] data = {new Lines(), new Lines(), new Lines()};

  // ---- stavba obrazovky
  private TextView label(float size, int color, boolean strong) { TextView t = new TextView(this); t.setTextSize(size); t.setTextColor(color); t.setSingleLine(true); t.setEllipsize(android.text.TextUtils.TruncateAt.END); if (strong) t.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL)); return t; }
  private TextView tab(String s, final int n) { TextView t = label(16, GREY, true); t.setText(s); t.setGravity(Gravity.CENTER); t.setPadding((int) (26 * dp), 0, (int) (26 * dp), 0); t.setOnClickListener(new View.OnClickListener() { @Override public void onClick(View v) { if (tab == n && album == null) lists[n].smoothScrollToPosition(0); album = null; tab = n; show(); } }); return t; }

  @Override protected void onCreate(Bundle b) {
    super.onCreate(b); dp = getResources().getDisplayMetrics().density; if (b != null) { tab = b.getInt("z"); wantAlbum = b.getLong("a"); }
    LinearLayout col = new LinearLayout(this); col.setOrientation(LinearLayout.VERTICAL); top = new LinearLayout(this); top.setGravity(Gravity.CENTER_VERTICAL); top.setPadding((int) (16 * dp), 0, (int) (16 * dp), 0);
    back = label(30, ACCENT, false); back.setText("‹"); back.setContentDescription("Zpět"); back.setGravity(Gravity.CENTER); back.setOnClickListener(new View.OnClickListener() { @Override public void onClick(View v) { onBackPressed(); } }); top.addView(back, new LinearLayout.LayoutParams((int) (40 * dp), (int) (56 * dp)));
    title = label(24, WHITE, true); top.addView(title, new LinearLayout.LayoutParams(0, -2, 1)); sub = label(14, GREY, false); top.addView(sub);
    gear = new Gear(this); gear.setOnClickListener(new View.OnClickListener() { @Override public void onClick(View v) { settings(); } }); LinearLayout.LayoutParams gp = new LinearLayout.LayoutParams((int) (48 * dp), (int) (56 * dp)); gp.rightMargin = (int) (-10 * dp); top.addView(gear, gp); col.addView(top, new LinearLayout.LayoutParams(-1, (int) (60 * dp)));
    FrameLayout mid = new FrameLayout(this); col.addView(mid, new LinearLayout.LayoutParams(-1, 0, 1));
    for (int i = 0; i < 3; i++) {
      ListView l = new ListView(this); l.setDivider(null); l.setSelector(new android.graphics.drawable.ColorDrawable(0)); l.setClipToPadding(false); l.setPadding(0, 0, 0, (int) (84 * dp)); l.setVerticalScrollBarEnabled(false); l.setAdapter(data[i]); if (i != 1) l.setFastScrollEnabled(true); lists[i] = l; mid.addView(l, new FrameLayout.LayoutParams(-1, -1));
    }
    empty = new LinearLayout(this); empty.setOrientation(LinearLayout.VERTICAL); empty.setGravity(Gravity.CENTER); empty.setPadding((int) (32 * dp), 0, (int) (32 * dp), 0); note = label(17, WHITE, false); note.setSingleLine(false); note.setGravity(Gravity.CENTER); empty.addView(note);
    button = label(16, 0xff18181a, true); button.setText("Povolit přístup"); button.setBackground(pill(ACCENT)); button.setPadding((int) (24 * dp), (int) (12 * dp), (int) (24 * dp), (int) (12 * dp)); LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(-2, -2); p.topMargin = (int) (20 * dp); empty.addView(button, p); button.setOnClickListener(new View.OnClickListener() { @Override public void onClick(View v) { ask(true); } }); mid.addView(empty, new FrameLayout.LayoutParams(-1, -1));
    bar = new LinearLayout(this); bar.setBackground(pill(0xf02e2e33)); int q = (int) (5 * dp); bar.setPadding(q, q, q, q); bar.setElevation(8 * dp); tPhotos = tab("Fotky", 0); tAlbums = tab("Alba", 1); bar.addView(tPhotos, new LinearLayout.LayoutParams(-2, (int) (42 * dp))); bar.addView(tAlbums, new LinearLayout.LayoutParams(-2, (int) (42 * dp)));
    FrameLayout.LayoutParams f = new FrameLayout.LayoutParams(-2, -2, Gravity.BOTTOM | Gravity.CENTER_HORIZONTAL); f.bottomMargin = (int) (18 * dp); mid.addView(bar, f);
    acts = actions(new Runnable() { @Override public void run() { share(picked.values()); } }, new Runnable() { @Override public void run() { delete(picked.values()); } }); mid.addView(acts, new FrameLayout.LayoutParams(f)); setContentView(col); show(); if (!allowed() && b == null) ask(false);
  }
  @Override protected void onSaveInstanceState(Bundle b) { super.onSaveInstanceState(b); b.putInt("z", tab); b.putLong("a", album == null ? 0 : album.id); }
  @Override public void onConfigurationChanged(Configuration c) { super.onConfigurationChanged(c); fill(); }

  private void show() {
    boolean ok = allowed(), none = lib != null && lib.photos.isEmpty() && lib.albums.isEmpty(); int n = album != null ? 2 : tab;
    for (int i = 0; i < 3; i++) lists[i].setVisibility(ok && !none && i == n ? View.VISIBLE : View.INVISIBLE);
    empty.setVisibility(!ok || none ? View.VISIBLE : View.GONE); note.setText(ok ? "Zatím tu nejsou žádné fotky." : "Aby galerie mohla ukázat fotky, potřebuje k nim přístup."); button.setVisibility(ok ? View.GONE : View.VISIBLE);
    boolean sel = !picked.isEmpty(); acts.setVisibility(sel ? View.VISIBLE : View.GONE);
    bar.setVisibility(ok && album == null && !sel ? View.VISIBLE : View.GONE); back.setText(sel ? "×" : "‹"); back.setContentDescription(sel ? "Zrušit výběr" : "Zpět"); back.setVisibility(album != null || sel ? View.VISIBLE : View.GONE); title.setText(sel ? "Vybráno " + picked.size() : album != null ? album.name : tab == 0 ? "Fotky" : "Alba");
    gear.setVisibility(tab == 1 && album == null && !sel ? View.VISIBLE : View.GONE);
    sub.setText(!ok || lib == null || sel ? "" : album != null ? Library.count(album.items.size(), album.video) : tab == 0 ? Library.count(lib.photos.size(), false) : "");
    tPhotos.setBackground(tab == 0 ? pill(ACCENT) : null); tPhotos.setTextColor(tab == 0 ? 0xff18181a : WHITE); tAlbums.setBackground(tab == 1 ? pill(ACCENT) : null); tAlbums.setTextColor(tab == 1 ? 0xff18181a : WHITE);
    int pad = (int) (26 * dp); tPhotos.setPadding(pad, 0, pad, 0); tAlbums.setPadding(pad, 0, pad, 0);
  }

  // ---- data
  private void fill() {
    if (lib == null) return; float w = getResources().getDisplayMetrics().widthPixels / dp; int c = Math.max(3, Math.round(w / 100)), a = Math.max(2, (int) (w / 180));
    Row.sizes[0] = (int) Math.min(400, w * dp / c); Row.sizes[1] = (int) Math.min(600, w * dp / a);
    data[0].set(lib.photos, null, c); data[1].set(null, lib.albums, a); if (album != null) data[2].set(album.items, null, c);
  }
  private void read() {
    if (!allowed()) { show(); return; } if (reading) { again = true; return; } reading = true;
    new Thread() { @Override public void run() { Library l = null; try { l = Library.read(getApplicationContext()); } catch (Exception ignored) { } final Library n = l; runOnUiThread(new Runnable() { @Override public void run() { got(n); } }); } }.start();
  }
  private void got(Library n) {
    reading = false; if (isDestroyed()) return;
    if (n != null && (lib == null || lib.sign != n.sign)) { // jinak se nic nezměnilo a obrazovka zůstane, jak je
      long id = album != null ? album.id : wantAlbum; wantAlbum = 0; lib = n; picked.clear(); album = null; if (id != 0) for (Library.Album a : n.albums) if (a.id == id) album = a; fill();
    }
    show(); if (lib != null) later(); if (again) { again = false; read(); }
  }
  @Override protected void onStart() {
    super.onStart(); read();
    if (Main.last >= 0) { int n = album != null ? 2 : tab; if (n != 1) { int r = data[n].find(Main.last); ListView l = lists[n]; if (r >= 0 && (r <= l.getFirstVisiblePosition() || r >= l.getLastVisiblePosition())) l.setSelectionFromTop(r, l.getHeight() / 3); } Main.last = -1; }
  }

  // ---- klepnutí
  @Override public void photo(List<Folder.Item> l, int at) {
    Folder.Item i = l.get(at); if (!picked.isEmpty()) { hold(l, at); return; } if (!i.video) { Main.view(this, l, at); return; }
    try { startActivity(new Intent(Intent.ACTION_VIEW).setDataAndType(i.uri(), i.mime.isEmpty() ? "video/*" : i.mime).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)); } catch (Exception e) { Toast.makeText(this, "V telefonu není přehrávač videí.", Toast.LENGTH_LONG).show(); }
  }
  @Override public void album(Library.Album a) { album = a; fill(); lists[2].setSelection(0); show(); }
  /** Podržení začne výběr, další klepnutí přidávají a ubírají. */
  @Override public void hold(List<Folder.Item> l, int at) { Folder.Item i = l.get(at); if (picked.remove(i.key()) == null) picked.put(i.key(), i); picks(); }
  @Override public boolean picked(Folder.Item i) { return !picked.isEmpty() && picked.containsKey(i.key()); }
  private void picks() { for (ListView l : lists) for (int i = 0; i < l.getChildCount(); i++) l.getChildAt(i).invalidate(); show(); }
  @Override void gone(List<Folder.Item> l) { picked.clear(); picks(); read(); }
  @Override public void onBackPressed() { if (!picked.isEmpty()) { picked.clear(); picks(); } else if (album != null) { album = null; show(); } else if (tab != 0) { tab = 0; show(); } else super.onBackPressed(); }

  private void ask(boolean pressed) {
    if (pressed && getPreferences(0).getBoolean("odmitl", false) && !shouldShowRequestPermissionRationale(need()[0])) { startActivity(new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:" + getPackageName()))); return; }
    requestPermissions(need(), 1);
  }
  @Override public void onRequestPermissionsResult(int q, String[] p, int[] r) { super.onRequestPermissionsResult(q, p, r); if (q != 1) return; if (r.length > 0) getPreferences(0).edit().putBoolean("odmitl", r[0] != PackageManager.PERMISSION_GRANTED).apply(); read(); }

  private final class Lines extends BaseAdapter implements SectionIndexer {
    private ArrayList<Library.Line> rows = new ArrayList<Library.Line>(), heads = new ArrayList<Library.Line>(); private String[] names = {}; private List<Folder.Item> photos; private List<Library.Album> albums; private int cols;
    void set(List<Folder.Item> p, List<Library.Album> a, int c) { photos = p; albums = a; cols = c; heads = new ArrayList<Library.Line>(); rows = p != null ? Library.months(p, c, heads) : Library.plain(a.size(), c); names = new String[heads.size()]; for (int i = 0; i < names.length; i++) names[i] = heads.get(i).head; notifyDataSetChanged(); }
    int find(long id) { if (photos != null) for (int r = 0; r < rows.size(); r++) { Library.Line l = rows.get(r); if (l.head == null) for (int i = l.from; i < l.to; i++) if (photos.get(i).id == id) return r; } return -1; }
    @Override public int getCount() { return rows.size(); }
    @Override public Object getItem(int i) { return rows.get(i); }
    @Override public long getItemId(int i) { return i; }
    @Override public boolean areAllItemsEnabled() { return false; }
    @Override public boolean isEnabled(int i) { return false; }
    @Override public View getView(int i, View v, ViewGroup g) { Row r = v == null ? new Row(Gallery.this) : (Row) v; r.set(rows.get(i), photos, albums, cols, Gallery.this); return r; }
    @Override public Object[] getSections() { return names; }
    @Override public int getPositionForSection(int s) { return heads.isEmpty() ? 0 : heads.get(Math.max(0, Math.min(s, heads.size() - 1))).from; }
    @Override public int getSectionForPosition(int p) { return rows.isEmpty() ? 0 : rows.get(Math.max(0, Math.min(p, rows.size() - 1))).section; }
  }
}
