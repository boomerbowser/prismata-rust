#!/bin/sh
# Builds the package with the SDK's own tools: no Gradle, and nothing downloaded.
set -eu
cd "$(dirname "$0")"
SDK=${ANDROID_HOME:-$HOME/Library/Android/sdk}; TOOLS=$SDK/build-tools/36.0.0; JAR=$SDK/platforms/android-37.0/android.jar
export JAVA_HOME="${JAVA_HOME:-/Applications/Android Studio.app/Contents/jbr/Contents/Home}"; PATH="$JAVA_HOME/bin:$PATH"
rm -rf build && mkdir -p build/classes
javac --release 17 -Xlint:-options -cp "$JAR" -d build/classes java/test/prismata/scroll/*.java
"$TOOLS/d8" --min-api 30 --lib "$JAR" --output build $(find build/classes -name '*.class')
"$TOOLS/aapt2" link -o build/scroll.unaligned.apk -I "$JAR" --manifest AndroidManifest.xml
(cd build && zip -q scroll.unaligned.apk classes.dex)
"$TOOLS/zipalign" -f 4 build/scroll.unaligned.apk build/scroll.apk
"$TOOLS/apksigner" sign --ks "$HOME/.android/debug.keystore" --ks-pass pass:android build/scroll.apk
echo build/scroll.apk
