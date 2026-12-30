package cz.zeroview;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.ClipData;
import android.content.DialogInterface;
import android.content.Intent;
import android.content.IntentSender;
import android.content.pm.PackageManager;
import android.database.Cursor;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.app.PendingIntent;
import android.media.MediaScannerConnection;
import android.net.Uri;
import android.os.Build;
import android.provider.MediaStore;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;

import java.io.File;
import java.util.ArrayList;
import java.util.Collection;
import java.util.List;

/** Společné pro galerii i prohlížeč: přístup k fotkám a aktualizace. */
abstract class Base extends Activity {
  private static boolean checked, asked; private static File update; private static int open;

  static String[] need() { return Build.VERSION.SDK_INT >= 33 ? new String[]{"android.permission.READ_MEDIA_IMAGES", "android.permission.READ_MEDIA_VIDEO"} : new String[]{"android.permission.READ_EXTERNAL_STORAGE"}; }
  boolean allowed() { return checkSelfPermission(need()[0]) == PackageManager.PERMISSION_GRANTED; }

  /** Až když je na obrazovce, co uživatel chtěl. */
  void later() {
    if (checked) return; checked = true;
    new Thread() { @Override public void run() { try { Thread.sleep(1500); final File f = Updater.check(getApplicationContext(), false, null); if (f != null) runOnUiThread(new Runnable() { @Override public void run() { update = f; offer(); } }); } catch (Exception ignored) { } } }.start();
  }
  private void offer() {
    if (isFinishing() || Updater.silent(this) || asked || !Updater.mayAsk(this)) return; asked = true; // když to jde bez ptaní, stačí počkat na odchod z aplikace
    new AlertDialog.Builder(this).setMessage("Je tu nová verze ZeroView.").setNegativeButton("Později", null).setPositiveButton("Nainstalovat", new DialogInterface.OnClickListener() { @Override public void onClick(DialogInterface d, int w) { File f = update; update = null; if (f != null && !Updater.install(Base.this, f, false)) say("Instalaci se nepodařilo otevřít. Zkus ozubené kolečko v Albech."); } }).show();
  }
  /** Okénko z ozubeného kolečka: verze a kontrola aktualizací hned teď. */
  void settings() {
    final float dp = getResources().getDisplayMetrics().density; String v = ""; try { v = getPackageManager().getPackageInfo(getPackageName(), 0).versionName; } catch (Exception ignored) { }
    LinearLayout l = new LinearLayout(this); l.setOrientation(LinearLayout.VERTICAL); int p = (int) (24 * dp); l.setPadding(p, (int) (10 * dp), p, (int) (6 * dp));
    final TextView state = new TextView(this); state.setTextSize(15); state.setTextColor(0xffb0b0b8); state.setText("Máš verzi " + v + "."); l.addView(state);
    final TextView go = new TextView(this); go.setText("Zkontrolovat aktualizace"); go.setTextSize(16); go.setTextColor(0xff18181a); go.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL)); go.setGravity(Gravity.CENTER); go.setBackground(pill(0xffff7a59)); LinearLayout.LayoutParams q = new LinearLayout.LayoutParams(-1, (int) (46 * dp)); q.topMargin = (int) (18 * dp); l.addView(go, q);
    final TextView web = new TextView(this); web.setText("Stáhnout v prohlížeči"); web.setTextSize(15); web.setTextColor(0xffff7a59); web.setGravity(Gravity.CENTER); web.setVisibility(View.GONE); l.addView(web, new LinearLayout.LayoutParams(-1, (int) (46 * dp)));
    web.setOnClickListener(new View.OnClickListener() { @Override public void onClick(View x) { try { startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(Updater.name(Base.this).isEmpty() ? "https://github.com/marek5721/zeroview" : Updater.PAGE + Updater.name(Base.this)))); } catch (Exception e) { say("V telefonu není prohlížeč."); } } });
    final AlertDialog d = new AlertDialog.Builder(this).setTitle("Nastavení").setView(l).setNegativeButton("Zavřít", null).show(); final String mine = v;
    go.setOnClickListener(new View.OnClickListener() { @Override public void onClick(View x) { go.setEnabled(false); go.setAlpha(0.45f); state.setText("Kontroluji…");
      new Thread() { @Override public void run() {
        File f = null; String t = "Máš nejnovější verzi " + mine + "."; final String[] fresh = {""};
        try { f = Updater.check(getApplicationContext(), true, new Updater.Progress() { @Override public void at(final String n, final int k) { fresh[0] = n; runOnUiThread(new Runnable() { @Override public void run() { state.setText("Stahuji verzi " + n + "… " + k + " %"); } }); } }); }
        catch (java.net.UnknownHostException e) { t = "Nejde se připojit k internetu."; } catch (Exception e) { t = "Kontrola se nepovedla, zkus to za chvíli znovu."; }
        final File file = f; final String text = t;
        runOnUiThread(new Runnable() { @Override public void run() {
          if (isDestroyed()) return; go.setEnabled(true); go.setAlpha(1); if (file == null) { state.setText(text); web.setVisibility(text.startsWith("Kontrola") ? View.VISIBLE : View.GONE); return; }
          update = null; asked = true; if (!d.isShowing()) { update = file; asked = false; offer(); return; } // okénko mezitím zavřel → jen nabídnout
          go.setText("Nainstalovat"); web.setVisibility(View.VISIBLE); final Runnable put = new Runnable() { @Override public void run() { state.setText(Updater.install(Base.this, file, false) ? "Nová verze je stažená, potvrď instalaci. Kdyby se instalace neotevřela, stáhni ji v prohlížeči." : "Instalaci se nepodařilo otevřít. Stáhni novou verzi v prohlížeči."); } };
          go.setOnClickListener(new View.OnClickListener() { @Override public void onClick(View y) { put.run(); } }); put.run();
        } });
      } }.start(); } });
  }
  @Override protected void onStart() { super.onStart(); open++; }
  @Override protected void onStop() { super.onStop(); if (--open <= 0 && update != null && Updater.silent(this)) { File f = update; update = null; Updater.install(this, f, true); } }

  // ---- sdílení a mazání
  /** Položky, které už v telefonu nejsou. */
  abstract void gone(List<Folder.Item> l);
  void say(String t) { Toast.makeText(this, t, Toast.LENGTH_LONG).show(); }

  GradientDrawable pill(int color) { GradientDrawable g = new GradientDrawable(); g.setColor(color); g.setCornerRadius(100 * getResources().getDisplayMetrics().density); return g; }
  /** Dvě tlačítka dole: Sdílet a Smazat. */
  LinearLayout actions(final Runnable share, final Runnable delete) {
    float dp = getResources().getDisplayMetrics().density; LinearLayout l = new LinearLayout(this); l.setBackground(pill(0xf02e2e33)); int p = (int) (5 * dp); l.setPadding(p, p, p, p); l.setElevation(8 * dp);
    for (int i = 0; i < 2; i++) { final Runnable r = i == 0 ? share : delete; TextView t = new TextView(this); t.setText(i == 0 ? "Sdílet" : "Smazat"); t.setTextSize(16); t.setTextColor(i == 0 ? 0xfff2f2f4 : 0xffff7a59); t.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL)); t.setGravity(Gravity.CENTER); t.setPadding((int) (26 * dp), 0, (int) (26 * dp), 0); t.setOnClickListener(new View.OnClickListener() { @Override public void onClick(View v) { r.run(); } }); l.addView(t, new LinearLayout.LayoutParams(-2, (int) (42 * dp))); }
    return l;
  }
  void share(ArrayList<Uri> l, String type) {
    if (l.isEmpty()) return; if (l.size() > 300) { say("Najednou jde sdílet nejvýš 300 položek."); return; }
    Intent i = new Intent(l.size() == 1 ? Intent.ACTION_SEND : Intent.ACTION_SEND_MULTIPLE).setType(type).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
    if (l.size() == 1) i.putExtra(Intent.EXTRA_STREAM, l.get(0)); else i.putParcelableArrayListExtra(Intent.EXTRA_STREAM, l);
    ClipData c = ClipData.newRawUri("", l.get(0)); for (int k = 1; k < l.size(); k++) c.addItem(new ClipData.Item(l.get(k))); i.setClipData(c);
    try { startActivity(Intent.createChooser(i, "Sdílet")); } catch (Exception e) { say("Tenhle soubor sdílet nejde."); }
  }
  void share(Collection<Folder.Item> l) {
    ArrayList<Uri> u = new ArrayList<Uri>(); boolean v = false, f = false; for (Folder.Item i : l) { u.add(i.uri()); if (i.video) v = true; else f = true; }
    share(u, v && f ? "*/*" : v ? "video/*" : l.size() == 1 && l.iterator().next().mime.startsWith("image/") ? l.iterator().next().mime : "image/*");
  }

  private ArrayList<Folder.Item> todo; private boolean working;
  void delete(Collection<Folder.Item> l) {
    if (l.isEmpty() || working) return; todo = new ArrayList<Folder.Item>(l);
    if (Build.VERSION.SDK_INT >= 30) { system(); return; } // tam se ptá sám Android
    if (checkSelfPermission("android.permission.WRITE_EXTERNAL_STORAGE") != PackageManager.PERMISSION_GRANTED) { requestPermissions(new String[]{"android.permission.WRITE_EXTERNAL_STORAGE"}, 3); return; }
    confirm();
  }
  private void confirm() {
    if (todo == null) return; int n = todo.size();
    new AlertDialog.Builder(this).setTitle(n > 1 ? "Smazat vybrané položky (" + n + ")?" : todo.get(0).video ? "Smazat video?" : "Smazat fotku?").setMessage("Smaže se z telefonu natrvalo, vrátit to nepůjde.").setNegativeButton("Zrušit", null)
      .setPositiveButton("Smazat", new DialogInterface.OnClickListener() { @Override public void onClick(DialogInterface d, int w) { erase(); } }).show();
  }
  /** Android 11 a novější: do koše, kde to 30 dní zůstane. */
  private void system() {
    try {
      ArrayList<Uri> u = new ArrayList<Uri>(); for (Folder.Item i : todo) u.add(i.uri());
      PendingIntent p = (PendingIntent) MediaStore.class.getMethod("createTrashRequest", android.content.ContentResolver.class, Collection.class, boolean.class).invoke(null, getContentResolver(), u, true); startIntentSenderForResult(p.getIntentSender(), 7, null, 0, 0, 0);
    } catch (Exception e) { say("Smazat se to nepodařilo."); }
  }
  private void erase() {
    if (working || todo == null) return; working = true; final ArrayList<Folder.Item> l = todo;
    new Thread() { @Override public void run() {
      final ArrayList<Folder.Item> ok = new ArrayList<Folder.Item>(); int failed = 0; IntentSender ask = null; ArrayList<Folder.Item> rest = new ArrayList<Folder.Item>();
      for (int k = 0; k < l.size(); k++) { Folder.Item i = l.get(k);
        try { if (remove(i)) ok.add(i); else failed++; }
        catch (SecurityException e) { ask = permit(e); if (ask != null) { rest.addAll(l.subList(k, l.size())); break; } failed++; } // Android 10 se ptá na každou zvlášť
        catch (Exception e) { failed++; }
      }
      final int bad = failed; final IntentSender a = ask; final ArrayList<Folder.Item> r = rest;
      runOnUiThread(new Runnable() { @Override public void run() {
        working = false; todo = r.isEmpty() ? null : r; if (isDestroyed()) return; if (!ok.isEmpty() || bad > 0) gone(ok);
        if (bad > 0) say("Smazat se nepodařilo: " + bad + ". Soubory na paměťové kartě Android aplikacím mazat nedovolí.");
        if (a != null) try { startIntentSenderForResult(a, 8, null, 0, 0, 0); } catch (Exception e) { say("Smazat se to nepodařilo."); }
      } });
    } }.start();
  }
  /** true, jen když soubor opravdu zmizel. */
  @SuppressWarnings("deprecation") private boolean remove(Folder.Item i) {
    String path = null; Cursor q = getContentResolver().query(i.uri(), new String[]{"_data"}, null, null, null); if (q != null) try { if (q.moveToFirst()) path = q.getString(0); } finally { q.close(); }
    int n = getContentResolver().delete(i.uri(), null, null); if (path == null) return n > 0;
    File f = new File(path); if (!f.exists() || f.delete()) return true;
    MediaScannerConnection.scanFile(this, new String[]{path}, null, null); return false; // zůstal na kartě → vrátit ho do seznamu
  }
  private static IntentSender permit(SecurityException e) {
    try { Object a = e.getClass().getMethod("getUserAction").invoke(e); return ((PendingIntent) a.getClass().getMethod("getActionIntent").invoke(a)).getIntentSender(); } catch (Exception x) { return null; }
  }
  @Override protected void onActivityResult(int q, int r, Intent d) {
    if (q == 7 && r == RESULT_OK && todo != null) { ArrayList<Folder.Item> l = todo; todo = null; gone(l); } else if (q == 8 && r == RESULT_OK) erase(); else if (q == 7 || q == 8) todo = null;
  }
  @Override public void onRequestPermissionsResult(int q, String[] p, int[] r) { if (q == 3) { if (r.length > 0 && r[0] == PackageManager.PERMISSION_GRANTED) confirm(); else say("Bez povolení nejde fotky mazat."); } }
}
