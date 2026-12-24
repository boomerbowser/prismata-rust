#!/bin/bash
# Builds, installs and starts the application, writing what it says to out/NAME.txt. Usage: run.sh NAME [top] [fast]
D=B935FF6E-0565-4FE5-A574-67C55769B47B; cd "$(dirname "$0")"; mkdir -p build out
xcrun -sdk iphonesimulator swiftc -target arm64-apple-ios17.0-simulator main.swift -o build/scroll || exit 1
bash bundle.sh s09scroll build/scroll '<key>UIApplicationSceneManifest</key><dict><key>UIApplicationSupportsMultipleScenes</key><false/></dict><key>CADisableMinimumFrameDurationOnPhone</key><true/>' >/dev/null
xcrun simctl install $D build/s09scroll.app; N=$1; shift
nohup xcrun simctl launch --console-pty --terminate-running-process $D test.prismata.s09scroll "$@" > out/$N.txt 2>&1 &
sleep 4; cat out/$N.txt
