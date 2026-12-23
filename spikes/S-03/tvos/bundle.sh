#!/bin/bash
# Makes the simulator application from the built binary. Run from spikes/S-03/tvos: ./bundle.sh BINARY
set -e; A=build/s03.app; rm -rf $A; mkdir -p $A; cp "$1" $A/s03
cat > $A/Info.plist <<P
<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>CFBundleExecutable</key><string>s03</string><key>CFBundleIdentifier</key><string>test.prismata.s03</string><key>CFBundleName</key><string>s03</string><key>CFBundlePackageType</key><string>APPL</string><key>CFBundleShortVersionString</key><string>0</string><key>CFBundleVersion</key><string>0</string><key>MinimumOSVersion</key><string>17.0</string><key>UIDeviceFamily</key><array><integer>3</integer></array><key>UILaunchScreen</key><dict/><key>UIApplicationSceneManifest</key><dict><key>UIApplicationSupportsMultipleScenes</key><false/><key>UISceneConfigurations</key><dict><key>UIWindowSceneSessionRoleApplication</key><array><dict><key>UISceneConfigurationName</key><string>main</string><key>UISceneDelegateClassName</key><string>S03Scene</string></dict></array></dict></dict></dict></plist>
P
codesign -s - --force $A 2>/dev/null; echo $PWD/$A
