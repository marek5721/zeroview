package cz.zeroview;

import android.content.ContentResolver;
import android.content.ContentUris;
import android.content.Context;
import android.database.Cursor;
import android.net.Uri;
import android.provider.MediaStore;
import android.provider.OpenableColumns;

import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.List;
import java.util.Locale;

/** Ostatní obrázky ze stejné složky – podle seznamu obrázků, který si Android vede sám. */
final class Folder {
  static final class Item {
    long id, bucket, time, length; String name = "", mime = ""; int turn, w, h; boolean video;
    String key() { return (video ? "v" : "f") + id; }
    Uri uri() { return ContentUris.withAppendedId(video ? MediaStore.Video.Media.EXTERNAL_CONTENT_URI : ALL, id); }
  }
  static final Uri ALL = MediaStore.Images.Media.EXTERNAL_CONTENT_URI;

  static String name(Context c, Uri u) {
    try { Cursor q = c.getContentResolver().query(u, new String[]{OpenableColumns.DISPLAY_NAME}, null, null, null); if (q != null) try { if (q.moveToFirst() && q.getString(0) != null) return q.getString(0); } finally { q.close(); } } catch (Exception ignored) { }
    String s = u.getLastPathSegment(); return s == null ? "" : s;
  }
  static String ext(String n) { int i = n.lastIndexOf('.'); String e = i < 0 ? "" : n.substring(i + 1).toLowerCase(Locale.ROOT); return e.matches("[a-z0-9]{1,5}") ? e : ""; }

  /** Kde v seznamu obrázků leží otevřený soubor: [číslo obrázku, číslo složky]. */
  private static long[] find(ContentResolver r, Uri u) {
    String where = null; String[] args = null;
    if ("media".equals(u.getAuthority())) { try { where = "_id=?"; args = new String[]{String.valueOf(ContentUris.parseId(u))}; } catch (Exception e) { where = null; } }
    else if ("com.android.providers.media.documents".equals(u.getAuthority()) && u.getLastPathSegment() != null && u.getLastPathSegment().startsWith("image:")) { where = "_id=?"; args = new String[]{u.getLastPathSegment().substring(6)}; }
    else if ("file".equals(u.getScheme())) { where = "_data=?"; args = new String[]{u.getPath()}; }
    long[] hit = where == null ? null : one(r, where, args); if (hit != null) return hit;
    String name = null; long size = -1;
    try { Cursor q = r.query(u, new String[]{OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE}, null, null, null); if (q != null) try { if (q.moveToFirst()) { name = q.getString(0); if (!q.isNull(1)) size = q.getLong(1); } } finally { q.close(); } } catch (Exception ignored) { }
    if (name == null) return null;
    return size > 0 ? one(r, "_display_name=? AND _size=?", new String[]{name, String.valueOf(size)}) : one(r, "_display_name=?", new String[]{name});
  }
  private static long[] one(ContentResolver r, String where, String[] args) {
    Cursor q = r.query(ALL, new String[]{"_id", "bucket_id"}, where, args, null); if (q == null) return null;
    try { return q.moveToFirst() ? new long[]{q.getLong(0), q.getLong(1)} : null; } finally { q.close(); }
  }
  static List<Item> list(Context c, Uri u, int[] at) {
    ArrayList<Item> l = new ArrayList<Item>(); ContentResolver r = c.getContentResolver(); long[] me = find(r, u); if (me == null) return l;
    Cursor q = r.query(ALL, new String[]{"_id", "_display_name", "datetaken", "date_modified", "mime_type", "width", "height", "orientation"}, "bucket_id=?", new String[]{String.valueOf(me[1])}, null); if (q == null) return l;
    try { while (q.moveToNext()) { Item i = new Item(); i.id = q.getLong(0); i.name = q.getString(1) == null ? "" : q.getString(1); i.time = q.getLong(2) > 0 ? q.getLong(2) : q.getLong(3) * 1000; i.mime = q.isNull(4) ? "" : q.getString(4); i.w = q.getInt(5); i.h = q.getInt(6); i.turn = q.getInt(7); l.add(i); } } finally { q.close(); }
    Collections.sort(l, new Comparator<Item>() { @Override public int compare(Item a, Item b) { return natural(a.name, b.name); } });
    for (int i = 0; i < l.size(); i++) if (l.get(i).id == me[0]) at[0] = i;
    return l;
  }
  /** obrázek2 před obrázek10 */
  static int natural(String a, String b) {
    int i = 0, j = 0;
    while (i < a.length() && j < b.length()) {
      char x = a.charAt(i), y = b.charAt(j);
      if (digit(x) && digit(y)) {
        int s = i, t = j; while (s < a.length() && a.charAt(s) == '0') s++; while (t < b.length() && b.charAt(t) == '0') t++;
        int e = s, f = t; while (e < a.length() && digit(a.charAt(e))) e++; while (f < b.length() && digit(b.charAt(f))) f++;
        if (e - s != f - t) return (e - s) - (f - t); int k = a.substring(s, e).compareTo(b.substring(t, f)); if (k != 0) return k; i = e; j = f;
      } else { int k = Character.toLowerCase(x) - Character.toLowerCase(y); if (k != 0) return k; i++; j++; }
    }
    int k = (a.length() - i) - (b.length() - j); return k != 0 ? k : a.compareTo(b);
  }
  private static boolean digit(char c) { return c >= '0' && c <= '9'; }
}
