#!/bin/bash
# Ubuntu ze zdrojáků Rustu vynechává napojení na Windows; vrátí ho podle původního vydání.
set -e; L=/usr/src/rustc-1.97.1/library
grep -q windows-link $L/std/Cargo.toml || printf "\n[target.'cfg(windows)'.dependencies.windows-link]\npath = \"../windows_link\"\n" >> $L/std/Cargo.toml
python3 - $L/Cargo.lock <<'P'
import re,sys
p=sys.argv[1];s=open(p).read()
if 'name = "windows-link"' not in s:
    s=s.replace('[[package]]\nname = "windows-sys"','[[package]]\nname = "windows-link"\nversion = "0.0.0"\n\n[[package]]\nname = "windows-sys"')
    a=s.index('[[package]]\nname = "std"\n'); b=s.index('\n]',a); s=s[:b]+'\n "windows-link",'+s[b:]
    open(p,'w').write(s)
P
