# ZeroView – jak vydat další verzi
Uživatel je Marek, píše česky a tyká; odpovídej krátce a bez programátorských výrazů. Před nahráním na GitHub si vyžádej souhlas.

1. Obnov složku `klic/` ze zálohy (soukromá, nikdy na GitHub): `podpisovy-klic-SOUKROMY.pem` (Windows, Linux), `android-SOUKROMY.p12` + `android-heslo-SOUKROME.txt`.
2. `scripts/priprava.sh` – nástroje a knihovny (Ubuntu 24.04).
3. Zkopíruj současný `latest.json` do `vydani/`, ať v něm zůstane Android. Zvyš `version` v `Cargo.toml`, pak `for T in win linux android; do T=$T scripts/build.sh; done`
4. `node scripts/make-release.js 1.0.1 vydani "Co je nového" win linux` – vznikne vše pro kořen repozitáře včetně `latest.json`.
5. Do `marek5721/zeroview` nahraj obsah `vydani/`, smaž soubory předchozí verze (`*-<stará>.zvu`, `*.apk`), aktualizuj odkaz na APK v `README.md` a složku `zdroj/`. GitHub drží starý `latest.json` až 5 minut.

Jen Android: zkopíruj současný `latest.json` do `vydani/` a spusť `node scripts/make-release.js 1.1.1 vydani "Co je nového" android`. Android má vlastní číslo verze (naposledy 1.1.3), počítače jsou na 1.0.1 (tlačítko Zkontrolovat aktualizace na úvodní obrazovce, `App::press_button`).

Marek chce změny pro Android sbírat a vydávat najednou, až řekne.

Instalace aktualizace na Androidu do verze 11 jde přes `ApkProvider` a instalátor telefonu (jako ZeroDrop). PackageInstaller session ve verzích 1.0.0–1.1.2 na jeho Xiaomi (MIUI, Android 9) neudělala nic, nevracet.

Kde co je: `src/decode.rs` formáty, `src/view.rs` okno, `src/update.rs` aktualizace, `src/setup.rs` instalace pro Windows, `android/` aplikace pro telefon (`Gallery` galerie, `Main` prohlížeč, `Base` mazání, sdílení a aktualizace; používá `zvdec` jako pomocný program), `native/zvheif.cc` HEIC/AVIF.
Pozor: Wine padá v ověřování certifikátů, když chybí složka `AppData/LocalLow`; spouštěj ho přes `env -i`. `ZEROVIEW_CAS=1` vypíše dobu do zobrazení, `ZEROVIEW_URL=http://127.0.0.1:…/latest.json` přesměruje aktualizace na zkušební server.
Nevyzkoušeno na skutečném zařízení při vydání 1.0.0: Windows, Wayland. Android 1.0.0 běží Markovi na Xiaomi s Androidem 9; galerie, mazání, sdílení a animace přejíždění a ruční kontrola aktualizací (1.1.0 až 1.1.2) před vydáním na telefonu neběžely.
