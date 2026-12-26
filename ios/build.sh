#!/bin/bash
# Builds the iPhone app on a Mac with Xcode, Rust and lld (brew install lld).
#   ios/build.sh             target/ios/DonkeyKong-empty.ipa, without the game: see ios/finish.py
#   ios/build.sh simulator   target/ios/simulator/DonkeyKong.app
set -euo pipefail
cd "$(dirname "$0")/.."
export IPHONEOS_DEPLOYMENT_TARGET=15.0

if [ "${1:-}" = simulator ]; then
    rust=aarch64-apple-ios-sim sdk=iphonesimulator flags=--simulator clang=arm64-apple-ios15.0-simulator out=target/ios/simulator
else
    rust=aarch64-apple-ios sdk=iphoneos flags= clang=arm64-apple-ios15.0 out=target/ios/Payload
fi
rustup target add "$rust"
cargo rustc --locked --release --lib --crate-type staticlib --target "$rust"

app="$out/DonkeyKong.app"
rm -rf "$out"
mkdir -p "$app"
python3 -I ios/core.py "$app/Frameworks" --empty $flags
frameworks=(-F "$app/Frameworks" -framework DKCore -rpath @executable_path/Frameworks)
for f in UIKit Foundation GLKit OpenGLES QuartzCore CoreGraphics AVFoundation GameController UniformTypeIdentifiers; do
    frameworks+=(-framework "$f")
done
xcrun -sdk "$sdk" clang -target "$clang" -O2 -fobjc-arc -Wall -Wno-deprecated-declarations -Werror=objc-method-access \
    ios/main.m "target/$rust/release/libdonkeykong_voxel.a" "${frameworks[@]}" -Wl,-dead_strip -o "$app/DonkeyKong"
cp ios/Info.plist ios/icons/*.png "$app/"
plutil -replace DTPlatformName -string "$sdk" "$app/Info.plist"
plutil -replace DTSDKName -string "$sdk$(xcrun -sdk "$sdk" --show-sdk-version)" "$app/Info.plist"

if [ "$sdk" = iphonesimulator ]; then
    codesign --force --sign - "$app/Frameworks/DKCore.framework"
    codesign --force --sign - "$app"
    echo "Built $app"
else
    strip -x "$app/DonkeyKong"
    # Sideloading apps sign it with your own Apple ID.
    (cd target/ios && rm -f DonkeyKong-empty.ipa && zip -qr DonkeyKong-empty.ipa Payload)
    echo "Built target/ios/DonkeyKong-empty.ipa"
fi
