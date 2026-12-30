package cz.zeroview;

import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageInstaller;
import android.os.Build;

import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.security.MessageDigest;

/** Nová verze z GitHubu. Cizí soubor Android sám odmítne – musí být podepsaný stejným klíčem jako ta nainstalovaná. */
final class Updater {
  private static final String BASE = "https://raw.githubusercontent.com/marek5721/zeroview/main/";
  private static final long EVERY = 4 * 3600 * 1000L, DAY = 24 * 3600 * 1000L, MAX = 90L << 20;

  private static SharedPreferences mem(Context c) { return c.getSharedPreferences("aktualizace", 0); }
  private static HttpURLConnection open(String u) throws IOException {
    HttpURLConnection c = (HttpURLConnection) new URL(u).openConnection(); c.setConnectTimeout(15000); c.setReadTimeout(30000); c.setUseCaches(false); c.setInstanceFollowRedirects(false);
    if (c.getResponseCode() != 200) { c.disconnect(); throw new IOException("HTTP"); } return c;
  }
  interface Progress { void at(String version, int percent); }
  /** Stažený a zkontrolovaný soubor s novou verzí, nebo null, když nic nového není. now = hned, bez ohledu na čas poslední kontroly. */
  static synchronized File check(Context c, boolean now, Progress p) throws Exception {
    File f = new File(c.getCacheDir(), "nova.apk"); int code = c.getPackageManager().getPackageInfo(c.getPackageName(), 0).versionCode, have = f.exists() ? mem(c).getInt("mam", 0) : 0; long time = System.currentTimeMillis();
    if (have <= code) { f.delete(); have = 0; }
    if (!now) { if (have > 0) return f; if (Math.abs(time - mem(c).getLong("kontrola", 0)) < EVERY) return null; }
    HttpURLConnection h = open(BASE + "latest.json"); InputStream i = h.getInputStream(); ByteArrayOutputStream o = new ByteArrayOutputStream(); byte[] b = new byte[65536]; int n;
    while ((n = i.read(b)) > 0) { o.write(b, 0, n); if (o.size() > 100000) throw new IOException("velikost"); } h.disconnect(); mem(c).edit().putLong("kontrola", time).apply();
    JSONObject j = new JSONObject(new String(o.toByteArray(), "UTF-8")).getJSONObject("android"); String name = j.getString("file"), sha = j.getString("sha256"), version = j.optString("version"); long size = j.getLong("size"); int fresh = j.getInt("code");
    if (name.matches("[A-Za-z0-9][A-Za-z0-9._-]*")) mem(c).edit().putString("soubor", name).apply();
    if (fresh <= code || size > MAX || !name.matches("[A-Za-z0-9][A-Za-z0-9._-]*") || sha.length() != 64) return null; if (fresh == have) return f;
    File part = new File(c.getCacheDir(), "nova.part"); h = open(BASE + name); MessageDigest d = MessageDigest.getInstance("SHA-256"); long got = 0; int last = -1;
    try { i = h.getInputStream(); FileOutputStream w = new FileOutputStream(part); try { while ((n = i.read(b)) > 0) { got += n; if (got > size) throw new IOException("velikost"); w.write(b, 0, n); d.update(b, 0, n); int k = (int) (got * 100 / size); if (p != null && k != last) p.at(version, last = k); } } finally { w.close(); }
      StringBuilder s = new StringBuilder(); for (byte x : d.digest()) s.append(String.format("%02x", x)); if (got != size || !s.toString().equalsIgnoreCase(sha)) throw new IOException("poškozené");
      f.delete(); if (!part.renameTo(f)) throw new IOException("uložení"); mem(c).edit().putInt("mam", fresh).apply(); return f;
    } finally { h.disconnect(); part.delete(); }
  }
  static boolean mayAsk(Context c) { long now = System.currentTimeMillis(); if (now - mem(c).getLong("dotaz", 0) < DAY) return false; mem(c).edit().putLong("dotaz", now).apply(); return true; }
  /** Od Androidu 12 smí aplikace aktualizovat sama sebe bez ptaní, pokud už se jednou aktualizovala vlastními silami. */
  @SuppressWarnings("deprecation") static boolean silent(Context c) { try { return Build.VERSION.SDK_INT >= 31 && !mem(c).getBoolean("ptat", false) && c.getPackageName().equals(c.getPackageManager().getInstallerPackageName(c.getPackageName())); } catch (Exception e) { return false; } }

  static final String PAGE = "https://github.com/marek5721/zeroview/raw/main/";
  /** Předá soubor instalátoru telefonu. Tahle cesta funguje i na Xiaomi, které instalaci „zevnitř" aplikace potichu zahodí. */
  static boolean hand(Context c) {
    try { c.startActivity(new Intent(Intent.ACTION_VIEW).setDataAndType(ApkProvider.FILE, ApkProvider.TYPE).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_ACTIVITY_NEW_TASK)); return true; } catch (Exception e) { return false; }
  }
  /** Jméno souboru poslední verze, pro stažení v prohlížeči. */
  static String name(Context c) { return mem(c).getString("soubor", ""); }

  /** Vrací false, když instalaci nešlo ani otevřít. */
  static boolean install(final Context x, final File f, final boolean quiet) {
    if (!quiet && Build.VERSION.SDK_INT < 31) return f.exists() && hand(x);
    final Context c = x.getApplicationContext();
    new Thread() { @Override public void run() {
      PackageInstaller.Session s = null;
      try {
        PackageInstaller pi = c.getPackageManager().getPackageInstaller(); PackageInstaller.SessionParams p = new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL); p.setAppPackageName(c.getPackageName()); p.setSize(f.length());
        if (Build.VERSION.SDK_INT >= 31) try { p.getClass().getMethod("setRequireUserAction", int.class).invoke(p, 2); } catch (Exception ignored) { }
        int id = pi.createSession(p); s = pi.openSession(id); OutputStream o = s.openWrite("zeroview", 0, f.length()); InputStream i = new FileInputStream(f); byte[] b = new byte[65536]; int n; while ((n = i.read(b)) > 0) o.write(b, 0, n); s.fsync(o); o.close(); i.close();
        Intent back = new Intent(c, Installed.class).putExtra("tise", quiet); int fl = PendingIntent.FLAG_UPDATE_CURRENT | (Build.VERSION.SDK_INT >= 31 ? 0x02000000 /* MUTABLE */ : 0);
        s.commit(PendingIntent.getBroadcast(c, id, back, fl).getIntentSender());
      } catch (Exception e) { if (s != null) s.abandon(); if (!quiet) hand(c); }
    } }.start(); return true;
  }
}
