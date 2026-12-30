package cz.zeroview;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;

import java.io.File;

/** Odpověď Androidu na instalaci: když chce potvrzení, ukáže se jeho vlastní okno. */
public final class Installed extends BroadcastReceiver {
  @Override public void onReceive(Context c, Intent i) {
    int s = i.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
    if (s == PackageInstaller.STATUS_PENDING_USER_ACTION) {
      Intent ask = (Intent) i.getParcelableExtra(Intent.EXTRA_INTENT); if (ask == null) return;
      if (i.getBooleanExtra("tise", false)) { c.getSharedPreferences("aktualizace", 0).edit().putBoolean("ptat", true).apply(); return; } // potichu to nejde → příště se zeptá
      try { c.startActivity(ask.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)); } catch (Exception ignored) { }
    } else if (s != PackageInstaller.STATUS_FAILURE_ABORTED) {
      if (s != PackageInstaller.STATUS_SUCCESS && !i.getBooleanExtra("tise", false)) android.widget.Toast.makeText(c, "Aktualizaci se nepodařilo nainstalovat.", android.widget.Toast.LENGTH_LONG).show();
      new File(c.getCacheDir(), "nova.apk").delete();
    }
  }
}
