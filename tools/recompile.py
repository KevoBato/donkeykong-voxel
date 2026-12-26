"""Turns the program in your own dkong.zip into C, in core/gen (kept out of Git).

    python -I tools/recompile.py [roms/dkong.zip]

Without core/gen the game still works: src/z80.rs then runs the ROM itself."""
import sys
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from recomp.analyze import analyze  # noqa: E402
from recomp.harvest import harvest_z80_entries  # noqa: E402
from recomp.transpile import transpile  # noqa: E402

PROGRAM = [0xBA70B88B, 0x5EC461EC, 0x1C97D324, 0xB9005AC0]
# RST 28h jumps through the table after it and never comes back.
NO_RETURN = frozenset({0x0028})


def main():
    path = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE.parent / "roms/dkong.zip"
    with zipfile.ZipFile(path) as z:
        chips = {i.CRC: z.read(i) for i in z.infolist() if i.file_size == 0x1000}
    rom = b"".join(chips[crc] for crc in PROGRAM)
    lines = (HERE / "dkong_entries.txt").read_text(encoding="utf-8").splitlines()
    known = {int(l.split()[0], 16): "" for l in lines if l.startswith("0x")}
    known.update(harvest_z80_entries(rom, dict(known), noreturn_rst=NO_RETURN))
    code = analyze(rom, extra_entries=sorted(known), noreturn_rst=NO_RETURN)
    out = HERE.parent / "core/gen"
    out.mkdir(exist_ok=True)
    transpile(code, out_dir=out, prefix="z80_gen", func_name="game_z80_run", sharded=True)
    print(f"{len(code.instructions)} instructions in {len(code.blocks)} blocks, {len(code.illegal_sites)} illegal")


main()
