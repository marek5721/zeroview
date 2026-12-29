#!/bin/bash
# Android balíček:  scripts/build-apk.sh <kam.apk>   (nejdřív T=android scripts/build.sh)
set -e; cd "$(dirname "$0")/.."; ROOT=$PWD; OUT=$1; W=/tmp/zv-apk; rm -rf $W; mkdir -p $W/{gen,obj,apk/lib/arm64-v8a}
V=${ZV_VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)}; IFS=. read a b c <<< "$V"; CODE=$((a*10000+b*100+c)); JAR=/usr/lib/android-sdk/platforms/android-23/android.jar
unset JAVA_TOOL_OPTIONS
sed "s/@CODE@/$CODE/;s/@VERSION@/$V/" android/AndroidManifest.xml > $W/AndroidManifest.xml
aapt package -f -m -J $W/gen -M $W/AndroidManifest.xml -S android/res -I $JAR -F $W/base.apk
javac -encoding UTF-8 -nowarn --release 8 -cp $JAR -d $W/obj $(find android/src $W/gen -name '*.java')
dalvik-exchange --dex --min-sdk-version=24 --output=$W/apk/classes.dex $W/obj
cp target/aarch64-unknown-linux-musl/release/zvdec $W/apk/lib/arm64-v8a/libzvdec.so
mkdir -p $W/apk/assets; cp /tmp/zv-licence.txt $W/apk/assets/licence.txt
cp $W/base.apk $W/u.apk; (cd $W/apk; zip -q -9 -r ../u.apk .)
zipalign -f -p 4 $W/u.apk $W/a.apk
apksigner sign --ks klic/android-SOUKROMY.p12 --ks-pass file:klic/android-heslo-SOUKROME.txt --ks-key-alias zeroview --v1-signing-enabled true --v2-signing-enabled true --v3-signing-enabled true --v4-signing-enabled false --out "$OUT" $W/a.apk
apksigner verify --min-sdk-version 24 --verbose "$OUT" | head -5; aapt dump badging "$OUT" | grep -E 'package|sdk|native|launchable'; ls -la "$OUT"
