#!/bin/zsh
# ./build.sh <macosx|iphonesimulator|appletvsimulator> [palette]. The scene and Prismata's own paint are Prismata SwiftUI's
# glass spike, read from that repository at a commit; only the panes here are new. Values come from core's record at a tag.
set -e
here=${0:a:h}; sdk=$1; palette=${2:-prism}; core=$here/../../../core; sister=$here/../../../swiftui; ref=v5.8.0; at=f0bdb79
out=$here/build/$sdk-$palette; app=$out/S14.app; rm -rf $out; mkdir -p $out/src
for f in Ground Model Paint; do git -C $sister show ${at}:spikes/glass/$f.swift > $out/src/$f.swift; done
git -C $sister show ${at}:spikes/glass/Glass.metal > $out/Glass.metal
git -C $sister show ${at}:spikes/glass/gen.mjs | sed "s/palettes\.prism/palettes.$palette/; s/'prism'/'$palette'/g" > $out/gen.mjs
# Haze's soft edge sits in a file that is otherwise the button board
git -C $sister show ${at}:spikes/glass/Button.swift | awk "/struct Soft/,/^}/" | (echo "import SwiftUI"; cat) > $out/src/Soft.swift
# the sister's stand-in for a system material gives way to this spike's
python3 - $out/src/Ground.swift <<'P'
import sys, re
p = sys.argv[1]; s = open(p).read()
a = s.index("struct SystemGlass"); b = s.index("/// One material on its rectangle."); s = s[:a] + s[b:]
s, n = re.subn(r"case \.system\(let n\): SystemGlass.*", "case .system(let n): NativePane(name: n, kind: k, mode: mode, radius: r)", s); assert n == 1
# the pane under test can be the upper one alone, over a lower pane that Prismata draws
s, n = re.subn(r"PlateView\(plate: pair\.lower, mode: mode, fill: fill,", "PlateView(plate: pair.lower, mode: mode, fill: arg(\"lower\") == \"own\" ? .known(bend: true, own: true) : fill,", s); assert n == 1
s = s.replace("if case .known = fill { fill } else { .opaque }", "if case .known = fill { fill } else { .known(bend: true, own: true) }")
open(p, "w").write(s)
P
if [[ $sdk == macosx ]]; then res=$app/Contents/Resources; bin=$app/Contents/MacOS; plist=$app/Contents/Info.plist; target=arm64-apple-macos26.0
elif [[ $sdk == appletvsimulator ]]; then res=$app; bin=$app; plist=$app/Info.plist; target=arm64-apple-tvos26.0-simulator
else res=$app; bin=$app; plist=$app/Info.plist; target=arm64-apple-ios26.0-simulator; fi
mkdir -p $res $bin; node $out/gen.mjs $core $ref $res
xcrun -sdk $sdk metal -O2 -target ${target/arm64/air64} -c $out/Glass.metal -o $out/glass.air; xcrun -sdk $sdk metallib $out/glass.air -o $res/default.metallib
xcrun -sdk $sdk swiftc -O -whole-module-optimization -swift-version 5 -target $target -parse-as-library $out/src/*.swift $here/src/*.swift -o $bin/S14
[[ $sdk == appletvsimulator ]] && family="<integer>3</integer>" || family="<integer>1</integer><integer>2</integer>"
cat > $plist <<P
<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>test.prismata.s14</string><key>CFBundleExecutable</key><string>S14</string><key>LSUIElement</key><true/>
<key>CFBundleName</key><string>S14</string><key>CFBundlePackageType</key><string>APPL</string><key>CFBundleVersion</key><string>1</string><key>CFBundleShortVersionString</key><string>1</string>
<key>UILaunchScreen</key><dict/><key>UIDeviceFamily</key><array>$family</array><key>NSHighResolutionCapable</key><true/>
<key>UIApplicationSceneManifest</key><dict><key>UIApplicationSupportsMultipleScenes</key><false/></dict>
<key>UIRequiresFullScreen</key><true/><key>UISupportedInterfaceOrientations~ipad</key><array><string>UIInterfaceOrientationLandscapeLeft</string><string>UIInterfaceOrientationLandscapeRight</string></array>
</dict></plist>
P
codesign -s - -f $app 2>/dev/null; echo $app
