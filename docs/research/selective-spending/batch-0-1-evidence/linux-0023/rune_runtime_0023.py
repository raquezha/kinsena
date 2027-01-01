"""Capture Rune Recap panel for cross-currency PHP Payday + USD Budget."""

import argparse
import importlib.util
from pathlib import Path

ROOT = Path("/home/raquezha/RQZ/personal/kinsena")
spec = importlib.util.spec_from_file_location(
    "rune_runtime",
    ROOT / "docs/research/selective-spending/batch-0-1-evidence/linux/rune-runtime.py",
)
rune_runtime = importlib.util.module_from_spec(spec)
spec.loader.exec_module(rune_runtime)


def capture_rune_recap(binary: Path, base: str, username: str, password: str, out_png: Path):
    w = rune_runtime.Window(binary.resolve(strict=True), out_png.parent, log_name="rune-0023.log")
    try:
        w.login(base, username, password)
        w.find("Spending", left=True)
        w.press("Spending", left=True)
        w.find("Recap")
        w.press("Recap")
        w.find("Bills \\(PHP Planned Payday\\)")
        w.find("different currency")
        pic = w.capture(out_png.stem)
        assert pic.exists()
    finally:
        w.close()


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("binary", type=Path)
    p.add_argument("base")
    p.add_argument("username")
    p.add_argument("password")
    p.add_argument("out_png", type=Path)
    args = p.parse_args()
    capture_rune_recap(args.binary, args.base, args.username, args.password, args.out_png)
