"""Builds the game core as an iPhone framework, DKCore.framework.

    python -I ios/core.py FOLDER [--simulator] [--empty]

It needs only clang and ld64.lld (LLVM), so it runs on Windows too. With
core/gen there it has code made from the ROM in it: never publish that one.
--empty leaves it out, which gives an app without a game."""
import plistlib
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FILES = ["glue", "cpurt", "hw", "i8035", "discrete", "audio", "video"]
OLDEST = "15.0"


def build(folder, simulator=False, empty=False):
    made = [] if empty else sorted((ROOT / "core/gen").glob("*.c"))
    if not empty and not any(f.name == "sound_gen.c" for f in made):
        raise SystemExit("Run tools/recompile.py first.")
    framework = Path(folder) / "DKCore.framework"
    shutil.rmtree(framework, ignore_errors=True)
    framework.mkdir(parents=True)
    target = f"arm64-apple-ios{OLDEST}" + ("-simulator" if simulator else "")
    with tempfile.TemporaryDirectory() as work:
        objects = []
        for source in [ROOT / f"core/{f}.c" for f in FILES] + made:
            objects.append(str(Path(work) / (source.stem + ".o")))
            subprocess.run(
                ["clang", "-target", target, "-nostdlibinc", "-isystem", str(ROOT / "ios/include"), "-I", str(ROOT / "core"),
                 "-std=c11", "-O2", "-fPIC", *(["-DDK_RECOMPILED"] if made else []), "-c", str(source), "-o", objects[-1]],
                check=True)
        platform = "ios-simulator" if simulator else "ios"
        subprocess.run(
            [shutil.which("ld64.lld") or "ld64.lld", "-arch", "arm64", "-platform_version", platform, OLDEST, OLDEST, "-dylib", "-adhoc_codesign",
             "-install_name", "@rpath/DKCore.framework/DKCore", "-exported_symbol", "_dk_*",
             *objects, str(ROOT / "ios/include/libSystem.tbd"), "-o", str(framework / "DKCore")],
            check=True)
    info = {
        "CFBundleDevelopmentRegion": "en", "CFBundleExecutable": "DKCore", "CFBundleName": "DKCore",
        "CFBundleIdentifier": "io.github.donkeykong-voxel.core", "CFBundleInfoDictionaryVersion": "6.0",
        "CFBundlePackageType": "FMWK", "CFBundleShortVersionString": "0.1.0", "CFBundleVersion": "1",
        "CFBundleSupportedPlatforms": ["iPhoneSimulator" if simulator else "iPhoneOS"], "MinimumOSVersion": OLDEST,
    }
    (framework / "Info.plist").write_bytes(plistlib.dumps(info))
    return framework


if __name__ == "__main__":
    words = sys.argv[1:]
    print(build(words[0], "--simulator" in words, "--empty" in words))
