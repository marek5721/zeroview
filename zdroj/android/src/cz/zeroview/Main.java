package cz.zeroview;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.DialogInterface;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Bitmap;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.widget.Toast;

import java.io.File;
import java.util.List;

public final class Main extends Activity implements Decoder.Sink, Photo.Swipe {
  private Photo view; private Decoder dec; private Uri uri; private List<Folder.Item> list; private int at; private int wanted; private boolean checked, asked; private File update;

  @Override protected void onCreate(Bundle b) {
    super.onCreate(b); view = new Photo(this, this); setContentView(view); view.requestFocus();
    if (b != null && b.getParcelable("u") != null) open((Uri) b.getParcelable("u"), null); else take(getIntent());
  }
  @Override protected void onSaveInstanceState(Bundle b) { super.onSaveInstanceState(b); b.putParcelable("u", uri); }
  @Override protected void onNewIntent(Intent i) { super.onNewIntent(i); setIntent(i); take(i); }
  private void take(Intent i) {
    Uri u = i.getData(); if (u == null && Intent.ACTION_SEND.equals(i.getAction())) u = (Uri) i.getParcelableExtra(Intent.EXTRA_STREAM);
    if (u != null) { list = null; open(u, null); } else if (uri == null) pick();
  }
  private void pick() {
    view.say("Vyber obrázek");
    try { startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("image/*"), 1); } catch (Exception e) { view.say("Otevři obrázek ze správce souborů."); }
  }
  @Override protected void onActivityResult(int q, int r, Intent d) { if (q == 1) { if (r == RESULT_OK && d != null && d.getData() != null) { list = null; open(d.getData(), null); } else if (uri == null) finish(); } }

  private void open(Uri u, String name) {
    uri = u; if (dec != null) dec.end(); dec = new Decoder(this, u, Folder.ext(name != null ? name : Folder.name(this, u)), this); dec.start();
  }
  @Override public void frame(final Decoder d, final Bitmap b, final float full, final boolean first) { runOnUiThread(new Runnable() { @Override public void run() { if (d == dec) { view.show(b, full, first); if (first) later(); } } }); }
  @Override public void failed(final Decoder d, final String t) { runOnUiThread(new Runnable() { @Override public void run() { if (d == dec) view.say(t); } }); }

  // ---- další obrázek ve složce
  private String need() { return Build.VERSION.SDK_INT >= 33 ? "android.permission.READ_MEDIA_IMAGES" : "android.permission.READ_EXTERNAL_STORAGE"; }
  @Override public void step(int dir) {
    if (uri == null) return;
    if (checkSelfPermission(need()) != PackageManager.PERMISSION_GRANTED) { wanted = dir; requestPermissions(new String[]{need()}, 2); return; }
    if (list == null) { int[] i = {0}; try { list = Folder.list(this, uri, i); } catch (Exception e) { list = null; } at = i[0]; }
    if (list == null || list.size() < 2) { if (list != null && list.isEmpty()) list = null; Toast.makeText(this, "Ve složce není další obrázek.", Toast.LENGTH_SHORT).show(); return; }
    at = (at + dir + list.size()) % list.size(); open(list.get(at).uri, list.get(at).name);
  }
  @Override public void onRequestPermissionsResult(int q, String[] p, int[] r) {
    if (q != 2) return; if (r.length > 0 && r[0] == PackageManager.PERMISSION_GRANTED) step(wanted); else Toast.makeText(this, "Bez přístupu k obrázkům nejde přepínat na další.", Toast.LENGTH_LONG).show();
  }

  // ---- aktualizace, až když je obrázek vidět
  private void later() {
    if (checked) return; checked = true;
    new Thread() { @Override public void run() { try { Thread.sleep(1500); final File f = Updater.check(Main.this); if (f != null) runOnUiThread(new Runnable() { @Override public void run() { update = f; offer(); } }); } catch (Exception ignored) { } } }.start();
  }
  private void offer() {
    if (isFinishing() || Updater.silent(this) || asked || !Updater.mayAsk(this)) return; asked = true; // když to jde bez ptaní, stačí počkat na odchod z aplikace
    new AlertDialog.Builder(this).setMessage("Je tu nová verze ZeroView.").setNegativeButton("Později", null).setPositiveButton("Nainstalovat", new DialogInterface.OnClickListener() { @Override public void onClick(DialogInterface d, int w) { File f = update; update = null; Updater.install(Main.this, f, false); } }).show();
  }
  @Override protected void onStart() { super.onStart(); if (dec != null) dec.pause(false); }
  @Override protected void onStop() { super.onStop(); if (dec != null) dec.pause(true); if (update != null && Updater.silent(this)) { File f = update; update = null; Updater.install(this, f, true); } }
  @Override protected void onDestroy() { if (dec != null) dec.end(); super.onDestroy(); }
}
