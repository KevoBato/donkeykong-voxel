"""Puts the game into the app that GitHub built without it.

    python -I ios/finish.py ipa/DonkeyKong-empty.ipa ipa/DonkeyKong.ipa

Adds the core with the programs recompiled from your ROM, and roms/dkong.zip.
The result is for your own devices only: never publish it."""
import sys
import tempfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "ios"))
from core import build  # noqa: E402

APP = "Payload/DonkeyKong.app/"
CORE = APP + "Frameworks/DKCore.framework/"


def main():
    empty, out = sys.argv[1:]
    with tempfile.TemporaryDirectory() as work, zipfile.ZipFile(empty) as old, \
            zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as new:
        core = build(work)
        if CORE + "DKCore" not in old.namelist():
            raise SystemExit("That app has no place for the core.")
        for item in old.infolist():
            data = old.read(item)
            if item.filename.startswith(CORE) and not item.is_dir():
                if "_CodeSignature" in item.filename:
                    continue
                data = (core / item.filename[len(CORE):]).read_bytes()
            new.writestr(item, data)
        rom = zipfile.ZipInfo(APP + "dkong.zip", (2026, 1, 1, 0, 0, 0))
        rom.create_system, rom.external_attr = 3, 0o100644 << 16
        new.writestr(rom, (ROOT / "roms/dkong.zip").read_bytes())
    print(f"{out}: {Path(out).stat().st_size} bytes")


main()
