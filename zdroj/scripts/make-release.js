// Vydání: zabalí programy, podepíše je a připraví složku pro GitHub.
//   node scripts/make-release.js <verze> <výstup> "Co je nového" [win linux android]
const fs = require('fs'), path = require('path'), zlib = require('zlib'), crypto = require('crypto'), { execFileSync } = require('child_process');
const root = path.join(__dirname, '..'), dep = process.env.DEP || '/home/claude/dep';
const [ver, out, notes = '', ...only] = process.argv.slice(2);
if (!/^\d+\.\d+\.\d+$/.test(ver || '')) { console.error('Chybí číslo verze.'); process.exit(1); }
const want = (p) => !only.length || only.includes(p);
const key = fs.readFileSync(path.join(root, 'klic', 'podpisovy-klic-SOUKROMY.pem'), 'utf8');
// co se teď nevydává, zůstane v latest.json, jak bylo (současný soubor předem zkopíruj do výstupu)
const old = path.join(out, 'latest.json'), desktop = want('win') || want('linux');
if (desktop && !(want('win') && want('linux'))) { console.error('Windows a Linux mají společné číslo verze, vydávej je spolu.'); process.exit(1); }
const T = path.join(root, 'target'), info = { ...(fs.existsSync(old) ? JSON.parse(fs.readFileSync(old, 'utf8')) : {}), ...(desktop ? { version: ver, notes } : {}) }, sh = (c, a, o = {}) => execFileSync(c, a, { stdio: ['ignore', 'inherit', 'inherit'], ...o });
fs.mkdirSync(out, { recursive: true });
const lic = path.join('/tmp', 'zv-licence.txt'); sh('python3', [path.join(__dirname, 'licence.py'), lic]);
const sha = (b) => crypto.createHash('sha256').update(b).digest('hex');

function pack(platform, files) {
  const parts = [];
  for (const [name, body] of files) {
    const n = Buffer.from(name), h = Buffer.alloc(2), l = Buffer.alloc(4); h.writeUInt16LE(n.length); l.writeUInt32LE(body.length); parts.push(h, n, l, body);
  }
  const data = zlib.gzipSync(Buffer.concat(parts), { level: 9 }), file = `ZeroView-${platform}-${ver}.zvu`, s = sha(data);
  fs.writeFileSync(path.join(out, file), data);
  info[platform] = { file, sha256: s, size: data.length, sig: crypto.sign(null, Buffer.from(`zeroview\n${platform}\n${ver}\n${s}`), key).toString('hex') };
  return path.join(out, file);
}
const common = [['VERZE', Buffer.from(ver)], ['licence.txt', fs.readFileSync(lic)]];
if (want('win')) {
  const p = pack('windows', [['ZeroView.exe', fs.readFileSync(T + '/x86_64-pc-windows-gnu/release/zeroview.exe')], ['zvheif.dll', fs.readFileSync(dep + '/out/win/zvheif.dll')], ...common]);
  sh(path.join(__dirname, 'build.sh'), ['setup', path.resolve(p)], { env: { ...process.env, T: 'win', ZV_VERSION: ver } });
  fs.copyFileSync(T + '/x86_64-pc-windows-gnu/release/zvsetup.exe', path.join(out, 'ZeroView-instalace.exe'));
}
if (want('linux')) {
  const files = [['zeroview', fs.readFileSync(T + '/x86_64-unknown-linux-gnu/release/zeroview')], ['libzvheif.so', fs.readFileSync(dep + '/out/linux/libzvheif.so')], ...common];
  pack('linux', files);
  const d = '/tmp/zv-deb'; fs.rmSync(d, { recursive: true, force: true });
  const put = (rel, body, mode = 0o644) => { const f = path.join(d, rel); fs.mkdirSync(path.dirname(f), { recursive: true }); fs.writeFileSync(f, body); fs.chmodSync(f, mode); };
  for (const [n, b] of files) if (n !== 'licence.txt') put('usr/lib/zeroview/' + n, b, n === 'zeroview' ? 0o755 : 0o644);
  put('usr/share/doc/zeroview/copyright', fs.readFileSync(lic));
  const mime = 'jpeg png apng vnd.mozilla.apng gif bmp x-bmp webp heic heif avif svg+xml svg+xml-compressed tiff vnd.microsoft.icon x-icon jxl jp2 jpx x-jp2-codestream vnd.adobe.photoshop x-psd x-tga x-exr vnd.radiance x-hdr x-dds qoi x-portable-anymap x-portable-bitmap x-portable-graymap x-portable-pixmap x-pcx vnd.zbrush.pcx x-canon-cr2 x-canon-cr3 x-nikon-nef x-nikon-nrw x-sony-arw x-sony-sr2 x-sony-srf x-adobe-dng x-fuji-raf x-olympus-orf x-panasonic-rw2 x-pentax-pef x-samsung-srw'.split(' ').map((m) => 'image/' + m).join(';');
  put('usr/share/applications/zeroview.desktop', `[Desktop Entry]\nType=Application\nName=ZeroView\nComment=Image viewer\nComment[cs]=Prohlížeč obrázků\nExec=zeroview %f\nIcon=zeroview\nTerminal=false\nStartupWMClass=zeroview\nCategories=Graphics;Viewer;\nMimeType=${mime};\n`);
  put('usr/share/icons/hicolor/scalable/apps/zeroview.svg', fs.readFileSync(root + '/assets/ikona.svg'));
  put('usr/share/icons/hicolor/256x256/apps/zeroview.png', fs.readFileSync(root + '/assets/ikona-256.png'));
  fs.mkdirSync(d + '/usr/bin'); fs.symlinkSync('../lib/zeroview/zeroview', d + '/usr/bin/zeroview');
  put('DEBIAN/control', `Package: zeroview\nVersion: ${ver}\nArchitecture: amd64\nMaintainer: marek5721 <marek5721@users.noreply.github.com>\nSection: graphics\nPriority: optional\nInstalled-Size: ${Math.round(files.reduce((a, f) => a + f[1].length, 0) / 1024)}\nDepends: libc6 (>= 2.31), libx11-6, libx11-xcb1, libxcursor1, libxi6, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, ca-certificates\nDescription: Prohlížeč obrázků\n Otevře běžné obrázky, HEIC, AVIF, SVG, RAW a další. Aktualizuje se sám z internetu.\n`);
  sh('dpkg-deb', ['--root-owner-group', '-Zxz', '-b', d, path.join(out, 'ZeroView-Linux.deb')]);
}
if (want('android')) {
  const file = `ZeroView-Android-${ver}.apk`; sh('bash', [path.join(__dirname, 'build-apk.sh'), path.resolve(out, file)], { env: { ...process.env, ZV_VERSION: ver } });
  const b = fs.readFileSync(path.join(out, file)), [x, y, z] = ver.split('.').map(Number);
  info.android = { version: ver, notes, file, code: x * 10000 + y * 100 + z, sha256: sha(b), size: b.length };
}
fs.writeFileSync(path.join(out, 'latest.json'), JSON.stringify(info, null, 1) + '\n');
console.log(fs.readdirSync(out).map((f) => `${f}  ${(fs.statSync(path.join(out, f)).size / 1e6).toFixed(1)} MB`).join('\n'));
