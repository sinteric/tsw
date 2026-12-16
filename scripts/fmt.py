#!/usr/bin/env python3
import subprocess
import sys

TOOLCHAIN = "nightly-2026-10-22"


def main() -> int:
    subprocess.run(
        ["rustup", "toolchain", "install", TOOLCHAIN, "--profile", "minimal", "--component", "rustfmt"],
        check=True,
        stdout=subprocess.DEVNULL,
    )
    cmd = ["cargo", f"+{TOOLCHAIN}", "fmt", "--all"]
    if "--check" in sys.argv[1:]:
        cmd += ["--", "--check"]
    return subprocess.run(cmd).returncode


if __name__ == "__main__":
    sys.exit(main())
