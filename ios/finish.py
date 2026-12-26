"""Puts your ROM set into the app that GitHub built without it.

    python -I ios/finish.py ipa/DonkeyKong-empty.ipa ipa/DonkeyKong.ipa

The result is for your own devices only: never publish it."""
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def main():
    empty, out = sys.argv[1:]
    with zipfile.ZipFile(empty) as old, zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as new:
        for item in old.infolist():
            new.writestr(item, old.read(item))
        rom = zipfile.ZipInfo("Payload/DonkeyKong.app/dkong.zip", (2026, 1, 1, 0, 0, 0))
        rom.create_system, rom.external_attr = 3, 0o100644 << 16
        new.writestr(rom, (ROOT / "roms/dkong.zip").read_bytes())
    print(f"{out}: {Path(out).stat().st_size} bytes")


main()
