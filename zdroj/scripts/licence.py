#!/usr/bin/env python3
# Posbírá texty licencí všeho, co je v programu.
import json,subprocess,os,glob,hashlib,sys
root=os.path.dirname(os.path.dirname(os.path.abspath(__file__))); dep=os.environ.get('DEP','/home/claude/dep')
m=json.loads(subprocess.run(['cargo','metadata','--format-version','1','--features','setup'],cwd=root,capture_output=True,text=True,check=True).stdout)
out=['ZeroView – prohlížeč obrázků','','Program používá knihovny níže. libheif a libde265 (licence LGPL) jsou na Windows a Linuxu v samostatném',
 'souboru zvheif.dll / libzvheif.so, který jde nahradit vlastním; na Androidu jsou uvnitř pomocného programu.','Zdrojové kódy a postup sestavení: https://github.com/marek5721/zeroview (složka zdroj)','Původní zdroje: github.com/strukturag/libheif 1.23.7, github.com/strukturag/libde265 1.1.3, github.com/videolan/dav1d 1.6.0','Písmo v hláškách: DejaVu Sans (dejavu-fonts.github.io), zmenšené na potřebná písmena.','']
texts={}
def add(name,path):
    t=open(path,encoding='utf-8',errors='replace').read().strip()
    texts.setdefault(hashlib.sha1(' '.join(t.split()).encode()).hexdigest(),[t,[]])[1].append(name)
for n,p in (('libheif','libheif-1.23.7/COPYING'),('libde265','libde265-1.1.3/COPYING'),('dav1d','dav1d-1.6.0/COPYING')): add(n,f'{dep}/{p}')
add('DejaVu Sans','/usr/share/doc/fonts-dejavu-core/copyright')
for p in sorted(m['packages'],key=lambda p:p['name']):
    if p['name']=='zeroview' or not p['source']: continue
    d=os.path.dirname(p['manifest_path']); out.append(f"{p['name']} {p['version']} – {p['license'] or 'viz text'}")
    for f in sorted(glob.glob(d+'/LICEN[CS]E*')+glob.glob(d+'/COPYING*')+glob.glob(d+'/UNLICENSE*')):
        if os.path.isfile(f): add(p['name'],f)
for t,n in texts.values(): out+=['','='*90,', '.join(dict.fromkeys(n)),'='*90,t]
open(sys.argv[1],'w',encoding='utf-8').write('\n'.join(out)+'\n')
