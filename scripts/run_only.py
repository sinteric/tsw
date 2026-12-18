#!/usr/bin/env python3
import subprocess
import sys

BUILDS = [
    ("wasmi", None),
    ("wasmtime", None),
    ("wasmi", "wasm32-unknown-unknown"),
]

COMPILER = ("oxc_",)


def run(cmd: list[str]) -> subprocess.CompletedProcess:
    return subprocess.run(cmd, check=True, capture_output=True, text=True)


def target(t: str | None) -> list[str]:
    return ["--target", t] if t else []


def main() -> int:
    bad = []
    for feature, t in BUILDS:
        where = f"tsw-host --features {feature}" + (f" --target {t}" if t else "")
        tree = run(
            ["cargo", "tree", "-p", "tsw-host", "--no-default-features", "--features", feature]
            + target(t)
            + ["-e", "normal,build", "--prefix", "none", "--format", "{p}"]
        ).stdout
        found = sorted({line.split()[0] for line in tree.splitlines() if line.startswith(COMPILER)})
        if found:
            bad.append(f"{where} pulls in the compiler: {', '.join(found)}")
        run(
            ["cargo", "clippy", "-p", "tsw-host", "--no-default-features", "--features", feature, "--lib"]
            + target(t)
            + ["--no-deps", "--", "-D", "warnings"]
        )
    run(["cargo", "clippy", "-p", "tsw", "--no-default-features", "--lib", "--no-deps", "--", "-D", "warnings"])
    for line in bad:
        print(line, file=sys.stderr)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
