#!/usr/bin/env python3
"""Kotlin's pages of the made-up guides beside the Rust app's: python3 beside.py <Kotlin's folder> <Rust's folder>."""
import difflib
import re
import sys
from pathlib import Path


def lines(page: Path) -> list[str]:
    text = re.sub(r"base64,[A-Za-z0-9+/=]{80,}", "base64,...", page.read_text(encoding="utf-8"))
    return text.replace("<", "\n<").split("\n")


def main() -> int:
    kotlin, rust = map(Path, sys.argv[1:3])
    pages = sorted(kotlin.glob("*.html"))
    apart = 0
    for page in pages:
        other = rust / page.name
        if other.is_file() and other.read_bytes() == page.read_bytes():
            continue
        apart += 1
        print(f"FAILED {page.name} is not Kotlin's")
        if other.is_file():
            for line in list(difflib.unified_diff(lines(page), lines(other), lineterm="", n=0))[2:22]:
                print("   ", line[:200])
    print(f"{len(pages) - apart} of {len(pages)} pages are Kotlin's, byte for byte")
    return 1 if apart or not pages else 0


if __name__ == "__main__":
    sys.exit(main())
