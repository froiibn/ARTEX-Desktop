"""Read the canonical native screen inventory from Section::ALL and label()."""
from pathlib import Path
import argparse
import json
import re


def source_sections(repo: Path) -> list[str]:
    source = (repo / "desktop/native/src/model.rs").read_text(encoding="utf-8")
    inventory = re.search(r"pub const ALL:\s*\[Self;\s*(\d+)\]\s*=\s*\[([^]]+)\];", source)
    labels = re.search(r"pub fn label\(self\)\s*->\s*&'static str\s*\{(.*?)\n\s*pub fn collection", source, re.S)
    if inventory is None or labels is None:
        raise ValueError("Canonical Section inventory/labels are unavailable")
    members = re.findall(r"Self::([A-Za-z0-9_]+)\s*,", inventory[2])
    names = dict(re.findall(r'Self::([A-Za-z0-9_]+)\s*=>\s*"([^"\\]*)"\s*,', labels[1]))
    if not members or len(members) != int(inventory[1]) or len(set(members)) != len(members):
        raise ValueError("Canonical Section inventory is inconsistent")
    result = [names.get(member, "") for member in members]
    if not all(result) or len(set(result)) != len(result):
        raise ValueError("Canonical Section labels are missing or duplicated")
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=Path, default=Path(__file__).resolve().parents[3])
    args = parser.parse_args()
    # ASCII JSON transports Korean labels through either PowerShell encoding.
    print(json.dumps(source_sections(args.repo)))
