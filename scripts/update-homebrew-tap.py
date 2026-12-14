#!/usr/bin/env python3
"""Update celesta-studio/homebrew-tap for a stable release.

`digests <release.json> <version>` reads the SHA-256 digests GitHub records
for the release's macOS DMG and the macOS and Linux CLI archives and prints
them as `name=value` lines for $GITHUB_OUTPUT. It fails unless the release is
published, stable, and has each asset uploaded exactly once.

`update <tap> <version> <dmg> <macos-cli> <linux-cli>` sets the version and
digests of the cask and of Formula/celesta-cli.rb, both kept in the tap. An
older version than a file's leaves it as it is, so releases finishing out of
order never downgrade it, and a file that is missing or this script cannot
read fails the update and changes nothing. It prints the files it changed.
"""

import argparse
import json
from pathlib import Path
import re
import sys

CASK = "Casks/celesta.rb"
FORMULA = "Formula/celesta-cli.rb"
ASSETS = {
    "dmg": "Celesta-{version}-macos-arm64.dmg",
    "macos-cli": "Celesta-{version}-macos-arm64-cli.tar.gz",
    "linux-cli": "Celesta-{version}-linux-x64.tar.gz",
}
VERSION_LINE = re.compile(r'^  version "([0-9]+\.[0-9]+\.[0-9]+)"$', re.MULTILINE)
SHA256_LINE = re.compile(r'^  sha256 "[a-f0-9]{64}"$', re.MULTILINE)
ANY_SHA256_LINE = re.compile(r'^[ \t]+sha256 "[a-f0-9]{64}"$', re.MULTILINE)
DIGEST = re.compile(r"sha256:([a-f0-9]{64})")


def release_digests(release, version):
    if release.get("draft") is not False or release.get("prerelease") is not False:
        sys.exit(f"Release {version} is not a published stable release")
    digests = {}
    for key, pattern in ASSETS.items():
        name = pattern.format(version=version)
        found = [asset for asset in release.get("assets", [])
                 if asset.get("name") == name and asset.get("state") == "uploaded"]
        match = DIGEST.fullmatch(found[0].get("digest") or "") if len(found) == 1 else None
        if not match:
            sys.exit(f"Expected one uploaded {name} with a SHA-256 digest in release {version}")
        digests[key] = match[1]
    return digests


def version_tuple(version):
    return tuple(map(int, version.split(".")))


def current_version(source, path):
    versions = VERSION_LINE.findall(source)
    if len(versions) != 1:
        sys.exit(f"Expected one version stanza in {path}")
    return versions[0]


def update_cask(source, version, sha256):
    """The cask for `version`, or None to leave it as it is."""
    current = current_version(source, CASK)
    if len(SHA256_LINE.findall(source)) != 1:
        sys.exit(f"Expected one SHA-256 stanza in {CASK}")
    if version_tuple(version) < version_tuple(current):
        print(f"Skipping the cask: {version} is older than the tap's {current}", file=sys.stderr)
        return None
    updated = VERSION_LINE.sub(f'  version "{version}"', source)
    updated = SHA256_LINE.sub(f'  sha256 "{sha256}"', updated)
    return None if updated == source else updated


def formula_digest_line(archive):
    """The url line naming `archive` and the sha256 line after it."""
    return re.compile(r'(url "[^"\n]*/Celesta-#\{version\}-' + re.escape(archive)
                      + r'"\n[ \t]+sha256 ")[a-f0-9]{64}(")')


def update_formula(source, version, macos_sha256, linux_sha256):
    """The formula for `version`, or None to leave it as it is. Each digest
    follows the url line of its archive, and the formula has no other: a
    digest left out would stay as it was under the new version."""
    current = current_version(source, FORMULA)
    archives = {"macos-arm64-cli.tar.gz": macos_sha256, "linux-x64.tar.gz": linux_sha256}
    lines = {archive: formula_digest_line(archive) for archive in archives}
    for archive, line in lines.items():
        if len(line.findall(source)) != 1:
            sys.exit(f"Expected one url for Celesta-#{{version}}-{archive} followed by its sha256 in {FORMULA}")
    if len(ANY_SHA256_LINE.findall(source)) != len(archives):
        sys.exit(f"Expected {len(archives)} SHA-256 stanzas in {FORMULA}, one per archive")
    if version_tuple(version) < version_tuple(current):
        print(f"Skipping the formula: {version} is older than the tap's {current}", file=sys.stderr)
        return None
    updated = VERSION_LINE.sub(f'  version "{version}"', source)
    for archive, line in lines.items():
        updated = line.sub(lambda match, digest=archives[archive]: f"{match[1]}{digest}{match[2]}", updated)
    return None if updated == source else updated


def update_tap(tap, version, digests):
    """Update the cask and the formula in the checkout `tap`; return the
    paths that changed, relative to it. Both are read and checked before
    either is written, and a missing one fails the update."""
    sources = {}
    for path in (CASK, FORMULA):
        if not (tap / path).is_file():
            sys.exit(f"{path} is not in the tap")
        sources[path] = (tap / path).read_text(encoding="utf-8")
    updates = {
        CASK: update_cask(sources[CASK], version, digests["dmg"]),
        FORMULA: update_formula(sources[FORMULA], version, digests["macos-cli"], digests["linux-cli"]),
    }
    changed = []
    for path, updated in updates.items():
        if updated is not None:
            (tap / path).write_text(updated, encoding="utf-8")
            changed.append(path)
    return changed


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    digests = commands.add_parser("digests")
    digests.add_argument("release", type=Path)
    digests.add_argument("version")
    update = commands.add_parser("update")
    update.add_argument("tap", type=Path)
    update.add_argument("version")
    for key in ASSETS:
        update.add_argument(key)
    args = parser.parse_args()
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", args.version):
        parser.error("The tap takes stable versions (1.2.3) only")
    if args.command == "digests":
        release = json.loads(args.release.read_text(encoding="utf-8"))
        for key, value in release_digests(release, args.version).items():
            print(f"{key}={value}")
    else:
        values = {key: vars(args)[key] for key in ASSETS}
        for key, value in values.items():
            if not re.fullmatch(r"[a-f0-9]{64}", value):
                parser.error(f"{key} must be a SHA-256 digest")
        for path in update_tap(args.tap, args.version, values):
            print(path)


if __name__ == "__main__":
    main()
