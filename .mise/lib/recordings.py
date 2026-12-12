"""The API recordings the browser UI tests replay (app/testing/recordings): what they were recorded from, and whether they still are.

`stamp` writes the hash of the recording's inputs after `record:api` replaced every recording; `check` fails when the inputs changed
since, or when a recording is not replayed by any UI test.
"""

import hashlib
import sys
from pathlib import Path

RECORDINGS = Path("app/testing/recordings")
STAMP = RECORDINGS / "inputs.sha256"
# What an API answer, a scenario's requests or the test seed depend on.
CRATES = (
    "api-acceptance",
    "bot-runtime",
    "bot-runtime-rig",
    "pairidaeza-search",
    "pairidaezad",
    "pairidaezad-engine",
    "pairidaezad-storage",
    "protocol",
    "webui",
)
FILES = (".mise/lib/seed-test-api.sql", ".mise/lib/test-api.sh")


def inputs():
    for crate in CRATES:
        root = Path("crates") / crate
        yield root / "Cargo.toml"
        for part in ("src", "postgres"):
            yield from (path for path in (root / part).rglob("*") if path.is_file())
    yield from map(Path, FILES)


def digest():
    hashed = hashlib.sha256()
    for path in sorted(inputs()):
        hashed.update(path.as_posix().encode())
        hashed.update(b"\0")
        hashed.update(hashlib.sha256(path.read_bytes()).digest())
    return hashed.hexdigest()


def check():
    errors = []
    if not STAMP.is_file() or STAMP.read_text().strip() != digest():
        errors.append("the API recordings are older than what they record (or missing): run `mise run record:api` and commit them")
    tests = [path.read_text(encoding="utf-8") for pattern in ("*.test.ts", "*.test.tsx") for path in Path("app").rglob(pattern)]
    for recording in sorted(RECORDINGS.glob("*.recording.json")):
        if not any(f"recordings/{recording.name}" in test for test in tests):
            errors.append(f"{recording}: no browser UI test replays it")
    if errors:
        raise SystemExit("\n".join(errors))


if __name__ == "__main__":
    match sys.argv[1:]:
        case ["stamp"]:
            STAMP.write_text(digest() + "\n")
        case ["check"]:
            check()
        case _:
            raise SystemExit("usage: recordings.py stamp|check")
