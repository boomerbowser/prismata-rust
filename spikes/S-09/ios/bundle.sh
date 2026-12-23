#!/bin/bash
# Makes the simulator application from the built binary. Run from spikes/S-02/ios: ./bundle.sh NAME BINARY
set -e; A=build/$1.app; rm -rf $A; mkdir -p $A; cp "$2" $A/$1
cat > $A/Info.plist <<P
<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>CFBundleExecutable</key><string>$1</string><key>CFBundleIdentifier</key><string>test.prismata.$1</string><key>CFBundleName</key><string>$1</string><key>CFBundlePackageType</key><string>APPL</string><key>CFBundleShortVersionString</key><string>0</string><key>CFBundleVersion</key><string>0</string><key>MinimumOSVersion</key><string>17.0</string><key>UIDeviceFamily</key><array><integer>1</integer><integer>2</integer></array><key>UILaunchScreen</key><dict/><key>LSRequiresIPhoneOS</key><true/>$3</dict></plist>
P
codesign -s - --force $A 2>/dev/null; echo $PWD/$A
