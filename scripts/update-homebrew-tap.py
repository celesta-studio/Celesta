#!/usr/bin/env python3
"""Update celesta-studio/homebrew-tap for a release.

The tap has two channels. The stable one, the `celesta` cask and
Formula/celesta-cli.rb, follows stable releases only. The beta one, the
`celesta@beta` cask and Formula/celesta-cli-beta.rb, follows the newest
release, pre-releases included, so a stable release moves it too when it is
newer than the beta the channel has.

`digests <release.json> <version>` reads the SHA-256 digests GitHub records
for the release's macOS DMG and the macOS and Linux CLI archives and prints
them as `name=value` lines for $GITHUB_OUTPUT. It fails unless the release is
published, marked a pre-release exactly when its version is one, and has each
asset uploaded exactly once.

`update <tap> <version> <dmg> <macos-cli> <linux-cli>` sets the version and
digests of the files of each channel the version belongs to. An older
version than a file's leaves it as it is, so releases finishing out of order
never downgrade it, and a file that is missing or this script cannot read
fails the update and changes nothing. It prints the files it changed.
"""

import argparse
import json
from pathlib import Path
import re
import sys

CASK = "Casks/celesta.rb"
FORMULA = "Formula/celesta-cli.rb"
BETA_CASK = "Casks/celesta@beta.rb"
BETA_FORMULA = "Formula/celesta-cli-beta.rb"
ASSETS = {
    "dmg": "Celesta-{version}-macos-arm64.dmg",
    "macos-cli": "Celesta-{version}-macos-arm64-cli.tar.gz",
    "linux-cli": "Celesta-{version}-linux-x64.tar.gz",
}
# MAJOR.MINOR.PATCH with an optional pre-release, as package.yml's tag check
# takes them.
VERSION = r"(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)(?:-[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?"
VERSION_LINE = re.compile(r'^  version "(' + VERSION + r')"$', re.MULTILINE)
SHA256_LINE = re.compile(r'^  sha256 "[a-f0-9]{64}"$', re.MULTILINE)
ANY_SHA256_LINE = re.compile(r'^[ \t]+sha256 "[a-f0-9]{64}"$', re.MULTILINE)
DIGEST = re.compile(r"sha256:([a-f0-9]{64})")


def is_prerelease(version):
    return "-" in version


def release_digests(release, version):
    if release.get("draft") is not False or release.get("prerelease") is not is_prerelease(version):
        kind = "pre-release" if is_prerelease(version) else "stable release"
        sys.exit(f"Release {version} is not a published {kind}")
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


def version_key(version):
    """A sort key in semver's precedence: a pre-release before its release,
    numeric identifiers before alphanumeric ones, a longer list after its
    prefix."""
    core, _, pre = version.partition("-")
    numbers = tuple(map(int, core.split(".")))
    if not pre:
        return numbers, (1,)
    identifiers = tuple((0, int(part), "") if part.isdigit() else (1, 0, part) for part in pre.split("."))
    return numbers, (0, identifiers)


def is_older(version, than):
    return version_key(version) < version_key(than)


def current_version(source, path):
    versions = VERSION_LINE.findall(source)
    if len(versions) != 1:
        sys.exit(f"Expected one version stanza in {path}")
    return versions[0]


def update_cask(source, version, sha256, path=CASK):
    """The cask for `version`, or None to leave it as it is."""
    current = current_version(source, path)
    if len(SHA256_LINE.findall(source)) != 1:
        sys.exit(f"Expected one SHA-256 stanza in {path}")
    if is_older(version, current):
        print(f"Skipping {path}: {version} is older than the tap's {current}", file=sys.stderr)
        return None
    updated = VERSION_LINE.sub(f'  version "{version}"', source)
    updated = SHA256_LINE.sub(f'  sha256 "{sha256}"', updated)
    return None if updated == source else updated


def formula_digest_line(archive):
    """The url line naming `archive` and the sha256 line after it."""
    return re.compile(r'(url "[^"\n]*/Celesta-#\{version\}-' + re.escape(archive)
                      + r'"\n[ \t]+sha256 ")[a-f0-9]{64}(")')


def update_formula(source, version, macos_sha256, linux_sha256, path=FORMULA):
    """The formula for `version`, or None to leave it as it is. Each digest
    follows the url line of its archive, and the formula has no other: a
    digest left out would stay as it was under the new version."""
    current = current_version(source, path)
    archives = {"macos-arm64-cli.tar.gz": macos_sha256, "linux-x64.tar.gz": linux_sha256}
    lines = {archive: formula_digest_line(archive) for archive in archives}
    for archive, line in lines.items():
        if len(line.findall(source)) != 1:
            sys.exit(f"Expected one url for Celesta-#{{version}}-{archive} followed by its sha256 in {path}")
    if len(ANY_SHA256_LINE.findall(source)) != len(archives):
        sys.exit(f"Expected {len(archives)} SHA-256 stanzas in {path}, one per archive")
    if is_older(version, current):
        print(f"Skipping {path}: {version} is older than the tap's {current}", file=sys.stderr)
        return None
    updated = VERSION_LINE.sub(f'  version "{version}"', source)
    for archive, line in lines.items():
        updated = line.sub(lambda match, digest=archives[archive]: f"{match[1]}{digest}{match[2]}", updated)
    return None if updated == source else updated


def update_tap(tap, version, digests):
    """Update the files of the channels `version` belongs to in the checkout
    `tap`; return the paths that changed, relative to it. Every file is read
    and checked before any is written, and a missing one fails the update."""
    casks = [BETA_CASK] if is_prerelease(version) else [CASK, BETA_CASK]
    formulas = [BETA_FORMULA] if is_prerelease(version) else [FORMULA, BETA_FORMULA]
    sources = {}
    for path in casks + formulas:
        if not (tap / path).is_file():
            sys.exit(f"{path} is not in the tap")
        sources[path] = (tap / path).read_text(encoding="utf-8")
    updates = {}
    for path, source in sources.items():
        if path in casks:
            updates[path] = update_cask(source, version, digests["dmg"], path)
        else:
            updates[path] = update_formula(source, version, digests["macos-cli"], digests["linux-cli"], path)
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
    if not re.fullmatch(VERSION, args.version):
        parser.error("The version must be MAJOR.MINOR.PATCH, with an optional pre-release (1.2.3-beta.1)")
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
