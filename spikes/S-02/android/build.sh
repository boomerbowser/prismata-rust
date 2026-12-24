#!/bin/sh
# Builds the spike's package with the SDK's own tools: no Gradle, and nothing downloaded.
# ./build.sh [aarch64|x86_64]
set -eu
cd "$(dirname "$0")"
SDK=${ANDROID_HOME:-$HOME/Library/Android/sdk}; TOOLS=$SDK/build-tools/36.0.0; JAR=$SDK/platforms/android-37.0/android.jar
NDK=${ANDROID_NDK_HOME:-/opt/homebrew/share/android-ndk}; BIN=$(echo "$NDK"/toolchains/llvm/prebuilt/*/bin)
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$BIN/aarch64-linux-android30-clang CC_aarch64_linux_android=$BIN/aarch64-linux-android30-clang AR_aarch64_linux_android=$BIN/llvm-ar
export JAVA_HOME="${JAVA_HOME:-/Applications/Android Studio.app/Contents/jbr/Contents/Home}" PATH="${JAVA_HOME:-/Applications/Android Studio.app/Contents/jbr/Contents/Home}/bin:$PATH"
cargo build --release --target aarch64-linux-android
rm -rf build && mkdir -p build/classes build/lib/arm64-v8a
javac --release 17 -Xlint:-options -cp "$JAR" -d build/classes java/test/prismata/s02/*.java
"$TOOLS/d8" --min-api 30 --lib "$JAR" --output build $(find build/classes -name '*.class')
"$BIN/llvm-strip" -o build/lib/arm64-v8a/libs02.so target/aarch64-linux-android/release/libs02.so
"$TOOLS/aapt2" compile --dir res -o build/res.zip
"$TOOLS/aapt2" link -o build/s02.unaligned.apk -I "$JAR" --manifest AndroidManifest.xml build/res.zip
(cd build && zip -q s02.unaligned.apk classes.dex && zip -q -0 s02.unaligned.apk lib/arm64-v8a/libs02.so)
"$TOOLS/zipalign" -P 16 -f 4 build/s02.unaligned.apk build/s02.apk
"$TOOLS/apksigner" sign --ks "$HOME/.android/debug.keystore" --ks-pass pass:android build/s02.apk
echo build/s02.apk
