package cz.zeroview;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;

import java.io.File;
import java.io.FileNotFoundException;

/** Půjčí instalátoru telefonu staženou novou verzi – jen tenhle jeden soubor a jen ke čtení. */
public final class ApkProvider extends ContentProvider {
  static final Uri FILE = Uri.parse("content://cz.zeroview.apk/ZeroView.apk"); static final String TYPE = "application/vnd.android.package-archive";
  private File file() { return new File(getContext().getCacheDir(), "nova.apk"); }
  @Override public boolean onCreate() { return true; }
  @Override public String getType(Uri u) { return TYPE; }
  @Override public ParcelFileDescriptor openFile(Uri u, String mode) throws FileNotFoundException { if (!FILE.equals(u) || !"r".equals(mode)) throw new FileNotFoundException(); return ParcelFileDescriptor.open(file(), ParcelFileDescriptor.MODE_READ_ONLY); }
  @Override public Cursor query(Uri u, String[] p, String s, String[] a, String o) {
    String[] c = p != null ? p : new String[]{OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE}; MatrixCursor m = new MatrixCursor(c, 1); Object[] v = new Object[c.length];
    for (int i = 0; i < c.length; i++) v[i] = OpenableColumns.DISPLAY_NAME.equals(c[i]) ? "ZeroView.apk" : OpenableColumns.SIZE.equals(c[i]) ? (Object) file().length() : null; m.addRow(v); return m;
  }
  @Override public Uri insert(Uri u, ContentValues v) { return null; }
  @Override public int delete(Uri u, String s, String[] a) { return 0; }
  @Override public int update(Uri u, ContentValues v, String s, String[] a) { return 0; }
}
