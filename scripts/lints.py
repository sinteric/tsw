#!/usr/bin/env python3
import sys
import tomllib


def main() -> int:
    with open("Cargo.toml", "rb") as f:
        root = tomllib.load(f)["workspace"]["lints"]
    with open("fuzz/Cargo.toml", "rb") as f:
        fuzz = tomllib.load(f).get("lints", {})
    if root == fuzz:
        return 0
    print("fuzz/Cargo.toml [lints] differs from [workspace.lints] in Cargo.toml")
    return 1


if __name__ == "__main__":
    sys.exit(main())
