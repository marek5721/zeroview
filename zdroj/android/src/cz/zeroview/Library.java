package cz.zeroview;

import android.content.ContentResolver;
import android.content.Context;
import android.database.Cursor;
import android.net.Uri;
import android.provider.MediaStore;

import java.util.ArrayList;
import java.util.Calendar;
import java.util.Collections;
import java.util.Comparator;
import java.util.HashMap;
import java.util.List;

/** Všechny fotky a videa v telefonu, rozdělené do alb. */
final class Library {
  static final class Album { long id; String name = ""; final ArrayList<Folder.Item> items = new ArrayList<Folder.Item>(); boolean video; int rank = 3; }
  /** Jeden řádek seznamu: nadpis měsíce, nebo několik fotek či alb vedle sebe. */
  static final class Line { String head; int from, to; int section; }

  final ArrayList<Folder.Item> photos = new ArrayList<Folder.Item>(); final ArrayList<Album> albums = new ArrayList<Album>(); long sign;

  static Library read(Context c) {
    Library l = new Library(); HashMap<Long, Album> by = new HashMap<Long, Album>(); ContentResolver r = c.getContentResolver();
    l.load(r, Folder.ALL, false, by); Album v = new Album(); v.id = -1; v.name = "Videa"; v.video = true; v.rank = 2; HashMap<Long, Album> skip = new HashMap<Long, Album>();
    Library w = new Library(); try { w.load(r, MediaStore.Video.Media.EXTERNAL_CONTENT_URI, true, skip); } catch (Exception ignored) { } v.items.addAll(w.photos);
    l.sort(by, v); l.sign = l.sign * 31 + w.sign; return l;
  }
  void sort(HashMap<Long, Album> by, Album videos) {
    Comparator<Folder.Item> newest = new Comparator<Folder.Item>() { @Override public int compare(Folder.Item a, Folder.Item b) { return a.time != b.time ? Long.compare(b.time, a.time) : Long.compare(b.id, a.id); } };
    Collections.sort(photos, newest); for (Album a : by.values()) { Collections.sort(a.items, newest); albums.add(a); } if (!videos.items.isEmpty()) { Collections.sort(videos.items, newest); albums.add(videos); }
    Collections.sort(albums, new Comparator<Album>() { @Override public int compare(Album a, Album b) { return a.rank != b.rank ? a.rank - b.rank : Long.compare(b.items.get(0).time, a.items.get(0).time); } });
  }
  private void load(ContentResolver r, Uri u, boolean video, HashMap<Long, Album> by) {
    String[] c = video ? new String[]{"_id", "_display_name", "bucket_id", "bucket_display_name", "datetaken", "date_modified", "mime_type", "width", "height", "duration"} : new String[]{"_id", "_display_name", "bucket_id", "bucket_display_name", "datetaken", "date_modified", "mime_type", "width", "height", "orientation"};
    Cursor q = r.query(u, c, null, null, null); if (q == null) return;
    try { while (q.moveToNext()) {
      Folder.Item i = new Folder.Item(); i.id = q.getLong(0); i.name = q.isNull(1) ? "" : q.getString(1); i.bucket = q.getLong(2); long taken = q.getLong(4), changed = q.getLong(5); i.time = taken > 0 ? taken : changed * 1000; i.mime = q.isNull(6) ? "" : q.getString(6).intern(); i.w = q.getInt(7); i.h = q.getInt(8); i.video = video; if (video) i.length = q.getLong(9); else i.turn = q.getInt(9);
      add(i, q.isNull(3) ? "" : q.getString(3), changed, by);
    } } finally { q.close(); }
  }
  void add(Folder.Item i, String bucket, long changed, HashMap<Long, Album> by) {
    photos.add(i); sign += (i.id * 1000003 + changed) * 31 + i.bucket; Album a = by.get(i.bucket);
    if (a == null) { a = new Album(); a.id = i.bucket; a.name = bucket.isEmpty() ? "Úložiště" : bucket; if (bucket.equals("Camera")) { a.name = "Fotoaparát"; a.rank = 0; } else if (bucket.equalsIgnoreCase("Screenshots")) { a.name = "Snímky obrazovky"; a.rank = 1; } else if (bucket.equalsIgnoreCase("Download") || bucket.equalsIgnoreCase("Downloads")) a.name = "Stažené"; by.put(i.bucket, a); }
    a.items.add(i);
  }

  private static final String[] MONTH = {"Leden", "Únor", "Březen", "Duben", "Květen", "Červen", "Červenec", "Srpen", "Září", "Říjen", "Listopad", "Prosinec"};
  /** Rozdělí fotky po měsících do řádků; heads dostane názvy pro rychlé posouvání. */
  static ArrayList<Line> months(List<Folder.Item> l, int cols, ArrayList<Line> heads) {
    ArrayList<Line> out = new ArrayList<Line>(); Calendar c = Calendar.getInstance(); int year = c.get(Calendar.YEAR), month = -1; long from = 0, to = 0; // začátek a konec právě zpracovávaného měsíce
    Line row = null;
    for (int i = 0; i < l.size(); i++) {
      long t = l.get(i).time;
      if (month < 0 || t < from || t >= to) {
        c.setTimeInMillis(t); month = c.get(Calendar.MONTH); int y = c.get(Calendar.YEAR); c.set(y, month, 1, 0, 0, 0); c.set(Calendar.MILLISECOND, 0); from = c.getTimeInMillis(); c.add(Calendar.MONTH, 1); to = c.getTimeInMillis();
        Line h = new Line(); h.head = MONTH[month] + (y == year ? "" : " " + y); h.section = heads.size(); h.from = out.size(); heads.add(h); out.add(h); row = null;
      }
      if (row == null || row.to - row.from == cols) { row = new Line(); row.from = i; row.to = i; row.section = heads.size() - 1; out.add(row); } row.to++;
    }
    return out;
  }
  static ArrayList<Line> plain(int n, int cols) { ArrayList<Line> out = new ArrayList<Line>(); for (int i = 0; i < n; i += cols) { Line r = new Line(); r.from = i; r.to = Math.min(n, i + cols); out.add(r); } return out; }
  static String count(int n, boolean video) { String s = String.valueOf(n); if (n >= 10000) s = s.substring(0, s.length() - 3) + "\u00a0" + s.substring(s.length() - 3); return s + (video ? n == 1 ? " video" : n > 1 && n < 5 ? " videa" : " videí" : n == 1 ? " fotka" : n > 1 && n < 5 ? " fotky" : " fotek"); }
}
