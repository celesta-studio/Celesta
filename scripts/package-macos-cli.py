#!/usr/bin/env python3
"""Assemble the macOS CLI archive, without the editor, from a built checkout.

The archive has the Linux archive's layout (scripts/package-linux.py):
bin/{celesta,celesta-exporter}, bin/runtime/ (Node.js and the React runtime
with its esbuild), and the bundled plugins under lib/celesta/plugins, where
plugin discovery looks beside a program outside an app bundle. The standard
FFmpeg plugin carries its libraries in its own Frameworks/, so the folder
works wherever it is moved or linked from (Homebrew's formula links
bin/celesta). package-macos.py builds the programs first in CI; run this one
with --skip-build after it.
"""

import argparse
import os
from pathlib import Path
import platform
import re
import shutil
import sys
import tempfile

import importlib.util

spec = importlib.util.spec_from_file_location("package_macos", Path(__file__).with_name("package-macos.py"))
packaging = importlib.util.module_from_spec(spec)
spec.loader.exec_module(packaging)
ROOT = packaging.ROOT
run = packaging.run
# The oldest macOS the Homebrew formula accepts (`depends_on macos: :tahoe`
# in Formula/celesta-cli.rb of celesta-studio/homebrew-tap). A program
# needing a later one would install where it cannot run.
FORMULA_MINIMUM_MACOS = (26, 0)
PROGRAMS = ("celesta", "celesta-exporter")


def cli_archive_name(version, arch):
    return f"Celesta-{version}-macos-{arch}-cli"


def check_system_only(binary, listing):
    """Fail unless `binary` (otool -L `listing`) links system libraries alone:
    the CLI's programs, Node.js and esbuild have no Frameworks/ to load from."""
    for line in listing.splitlines()[1:]:
        dependency = line.strip().split(" (compatibility version", 1)[0]
        if dependency and not dependency.startswith(packaging.SYSTEM_LIBRARIES):
            raise RuntimeError(f"{binary} links {dependency}, which the CLI archive does not bundle")


def homebrew_install_id(library):
    """The install ID a plugin library gets. Homebrew's formula
    (`preserve_rpath`, in celesta-studio/homebrew-tap) keeps an @rpath ID;
    it rewrites any other to its opt/ path and re-signs the library ad hoc,
    which a program signed with the Developer ID and the hardened runtime
    refuses to load. Programs load the libraries by their @executable_path
    load commands, never by ID."""
    return f"@rpath/{library.name}"


def check_homebrew_keeps(binary, dylib_id, rpaths):
    """Fail on what Homebrew would rewrite, and so re-sign, in `binary`: a
    dylib ID other than @rpath, or an rpath that is not relative."""
    if dylib_id is not None and not dylib_id.startswith("@rpath/"):
        raise RuntimeError(f"Homebrew would rewrite and re-sign {binary}: its ID is {dylib_id}")
    for rpath in rpaths:
        if not rpath.startswith(("@loader_path", "@executable_path", "@rpath")):
            raise RuntimeError(f"Homebrew would rewrite and re-sign {binary}: it has the rpath {rpath}")


def dependency_listing(listing, dylib_id):
    """`otool -L`'s `listing` without a library's own install name, which it
    prints before the dependencies: validate_dependencies would take an
    @rpath ID for an unbundled dependency. check_homebrew_keeps checks the
    ID. A program (no `dylib_id`) keeps its listing."""
    if dylib_id is None:
        return listing
    header, *entries = listing.splitlines(keepends=True)
    if not entries or entries[0].strip().split(" (compatibility version", 1)[0] != dylib_id:
        raise RuntimeError(f"Expected {listing.splitlines()[0]} to start with its install name {dylib_id}")
    return header + "".join(entries[1:])


def load_commands(binary):
    """`binary`'s dylib ID (None for a program) and rpaths, from otool -l."""
    dylib_id, rpaths = None, []
    for command in run("otool", "-arch", platform.machine(), "-l", binary, capture=True).split("Load command "):
        field = re.search(r"\bname (\S+)|\bpath (\S+)", command)
        if "cmd LC_ID_DYLIB\n" in command and field:
            dylib_id = field[1]
        elif "cmd LC_RPATH\n" in command and field:
            rpaths.append(field[2])
    return dylib_id, rpaths


def check_minimum_macos(minimum):
    if minimum > FORMULA_MINIMUM_MACOS:
        raise RuntimeError(f"The programs need macOS {'.'.join(map(str, minimum))}, but the Homebrew formula "
                           f"accepts {'.'.join(map(str, FORMULA_MINIMUM_MACOS))}; update both")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--version", default="0.0.0")
    parser.add_argument("--node-version", default="26.15.1")
    parser.add_argument("--sign-identity", help="Developer ID Application certificate identity")
    parser.add_argument("--notary-profile", help="Existing notarytool Keychain profile; uploads to Apple")
    parser.add_argument("--skip-build", action="store_true", help="Reuse the current native release binaries and React dist")
    args = parser.parse_args()
    if sys.platform != "darwin":
        parser.error("Run on macOS; the Apple SDK and signing tools are required.")
    if not re.fullmatch(r"\d+\.\d+\.\d+(?:-[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?", args.version):
        parser.error("--version must have the form 1.2.3 or 1.2.3-prerelease")
    if not re.fullmatch(r"\d+\.\d+\.\d+", args.node_version):
        parser.error("--node-version must have the form 1.2.3")
    if args.notary_profile and not args.sign_identity:
        parser.error("--notary-profile requires --sign-identity")
    architectures = {"arm64": ("arm64", "aarch64-apple-darwin"), "x86_64": ("x64", "x86_64-apple-darwin")}
    if platform.machine() not in architectures:
        parser.error("Only Apple Silicon and Intel Macs are supported")
    arch, target = architectures[platform.machine()]
    for tool in ("cargo", "node", "pnpm", "brew", "dylibbundler", "install_name_tool", "otool", "lipo", "codesign",
                 "ditto", "tar", "xcrun"):
        if not shutil.which(tool):
            parser.error(f"Missing required tool: {tool}")

    output = ROOT / "target/packages"
    output.mkdir(parents=True, exist_ok=True)
    name = cli_archive_name(args.version, arch)
    archive = output / f"{name}.tar.gz"
    if archive.exists():
        parser.error(f"Output already exists: {archive}")
    # The CLI links no update checks, so the kind does not matter; without
    # `updates`, a build here would not reuse package-macos.py's.
    build_env = packaging.cargo_build_env(os.environ, target, updates=False)
    if not args.skip_build:
        run("pnpm", "install", "--frozen-lockfile")
        run("pnpm", "--dir", "packages/react", "run", "codegen")
        run("pnpm", "run", "build:runtime")
        run("cargo", "build", "--release", "--locked", "-p", "celesta-cli", "-p", "celesta-exporter", env=build_env)

    with tempfile.TemporaryDirectory(prefix="celesta-macos-cli-", dir=output) as directory:
        install = Path(directory) / name
        bin = install / "bin"
        runtime = bin / "runtime"
        runtime.mkdir(parents=True)
        for program in PROGRAMS:
            shutil.copy2(ROOT / "target" / target / "release" / program, bin / program)
        node = runtime / "node"
        packaging.stage_node(args.node_version, arch, node, runtime / "NODE-LICENSE")
        run(node, ROOT / "scripts/stage-react-runtime.mjs", runtime / "react")
        esbuild = runtime / "react/node_modules/@esbuild" / f"darwin-{arch}" / "bin/esbuild"
        if not esbuild.is_file():
            raise RuntimeError(f"Missing esbuild for darwin-{arch}: {esbuild}")

        plugins = install / "lib/celesta/plugins"
        codec_env = {key: value for key, value in build_env.items() if key != "CARGO_TARGET_DIR"}
        run(node, ROOT / "scripts/plugins/build.mts", ROOT / "plugins/ffmpeg",
            "--distribution", "--out", plugins, "--target", target, env=codec_env)
        codec = plugins / "ffmpeg"
        program = packaging.plugin_program(codec)
        frameworks = os.path.relpath(codec / "Frameworks", program.parent)
        codec_libraries = packaging.bundle_libraries([program], codec / "Frameworks", f"@executable_path/{frameworks}/")
        for library in sorted((codec / "Frameworks").iterdir()):
            run("install_name_tool", "-id", homebrew_install_id(library), library)
        run(node, ROOT / "scripts/plugins/build.mts", ROOT / "plugins/avfoundation",
            "--distribution", "--out", plugins, "--target", target, env=codec_env)
        avfoundation = packaging.plugin_program(plugins / "avfoundation")

        packaging.collect_licenses(install, target)
        cellar = Path(run("brew", "--cellar", capture=True)).resolve()
        packaging.collect_formula_notices(install / "licenses", packaging.library_formulas(codec_libraries, cellar),
                                          required=packaging.STANDARD_NATIVE_FORMULAS)
        shutil.copy2(ROOT / "README.md", install / "README.md")

        native = packaging.macho_files(install)
        own = {bin / program for program in PROGRAMS} | {node, esbuild}
        if not (own | {program, avfoundation}).issubset(native):
            raise RuntimeError("The CLI, exporter, Node.js, esbuild, and the media plugins must all be Mach-O executables")
        minimum = (0, 0)
        for binary in native:
            run("lipo", binary, "-verify_arch", platform.machine())
            listing = run("otool", "-arch", platform.machine(), "-L", binary, capture=True)
            if binary in own:
                check_system_only(binary, listing)
            dylib_id, rpaths = load_commands(binary)
            packaging.validate_dependencies(binary, install, dependency_listing(listing, dylib_id))
            check_homebrew_keeps(binary, dylib_id, rpaths)
            minimum = max(minimum, packaging.minimum_version(
                run("otool", "-arch", platform.machine(), "-l", binary, capture=True)))
        check_minimum_macos(minimum)

        for path in (install, *install.rglob("*")):
            if not path.is_symlink():
                path.chmod(path.stat().st_mode & ~0o022)
        run("xattr", "-cr", install)
        signing = ["--force", "--sign", args.sign_identity or "-"]
        if args.sign_identity:
            signing += ["--options", "runtime", "--timestamp"]
        for binary in native:
            extra = ["--entitlements", ROOT / "packaging/macos/node-entitlements.plist"] if binary == node else []
            run("codesign", *signing, *extra, binary)
            run("codesign", "--verify", "--strict", binary)
        if args.notary_profile:
            # A tarball cannot carry a stapled ticket; Gatekeeper finds the
            # notarization of each signed program online instead.
            submission = Path(directory) / f"{name}.zip"
            run("ditto", "-c", "-k", "--keepParent", install, submission)
            packaging.notarize(submission, args.notary_profile)

        staged = Path(directory) / archive.name
        run("tar", "--no-mac-metadata", "-czf", staged, "-C", directory, name,
            env={**os.environ, "COPYFILE_DISABLE": "1"})
        # Exclusive publication never replaces a previous archive, even after a race.
        os.link(staged, archive)
    print(f"macOS CLI archive: {archive}\nMinimum macOS: {'.'.join(map(str, minimum))}")
    if not args.notary_profile:
        print("Development build: not notarized for public distribution.")


if __name__ == "__main__":
    main()
