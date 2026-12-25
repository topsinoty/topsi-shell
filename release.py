import json
import sys
import tomllib
from pathlib import Path

import jsonschema

PAGES = "https://topsinoty.github.io"


def release(tag):
    descriptor = tomllib.loads(Path("package.toml").read_text())
    if tag != f"v{descriptor['version']}":
        raise SystemExit(f"{tag} does not match package.toml version {descriptor['version']}")
    record = {key: value for key, value in descriptor.items() if value != []}
    record["wasm"] = f"{PAGES}/topsi-{descriptor['id']}/{descriptor['version']}/package.wasm"
    jsonschema.validate(record, json.loads(Path("release.schema.json").read_text()))
    return record


if __name__ == "__main__":
    out = Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    (out / "release.json").write_text(json.dumps(release(sys.argv[1]), indent=2, sort_keys=True) + "\n")
