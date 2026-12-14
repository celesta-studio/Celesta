"""Portable checks for macOS package validation; no Apple tools are mocked as passing."""

import importlib.util
import json
import plistlib
from pathlib import Path
import re
import sys
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("package_macos", Path(__file__).with_name("package-macos.py"))
packaging = importlib.util.module_from_spec(spec)
spec.loader.exec_module(packaging)
cli_spec = importlib.util.spec_from_file_location("package_macos_cli", Path(__file__).with_name("package-macos-cli.py"))
cli_packaging = importlib.util.module_from_spec(cli_spec)
cli_spec.loader.exec_module(cli_packaging)


class MacPackageValidationTests(unittest.TestCase):
    def test_only_a_release_build_checks_for_updates(self):
        base = {"PATH": "/usr/bin", "CELESTA_UPDATE_KIND": "linux-archive", "RUSTFLAGS": "-Cfoo"}
        release = packaging.cargo_build_env(base, "aarch64-apple-darwin", updates=True)
        self.assertEqual(release["CELESTA_UPDATE_KIND"], "macos-app")
        self.assertEqual(release["CARGO_BUILD_TARGET"], "aarch64-apple-darwin")
        self.assertIn("-headerpad_max_install_names", release["RUSTFLAGS"])
        self.assertTrue(release["RUSTFLAGS"].startswith("-Cfoo"))
        # A developer's shell cannot leak the kind into a test package.
        test = packaging.cargo_build_env(base, "aarch64-apple-darwin", updates=False)
        self.assertNotIn("CELESTA_UPDATE_KIND", test)
        self.assertEqual(base["CELESTA_UPDATE_KIND"], "linux-archive")

    def test_captured_unicode_metadata_ignores_the_windows_ansi_code_page(self):
        payload = json.dumps({"description": "あ / codec"}, ensure_ascii=False).encode("utf-8")
        # Cargo emits UTF-8 even when Python's Windows default is cp1252.
        # Exercise the real pipe/decoder rather than mocking a decoded result.
        with patch("subprocess._text_encoding", return_value="cp1252"):
            captured = packaging.run(sys.executable, "-c",
                f"import sys; sys.stdout.buffer.write(bytes.fromhex('{payload.hex()}'))", capture=True)
        self.assertEqual(json.loads(captured), {"description": "あ / codec"})

    def test_formula_notices_are_copied_and_a_formula_without_one_fails(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            prefix = root / "opus"
            prefix.mkdir()
            (prefix / "COPYING").write_text("BSD")
            (prefix / "README").write_text("not a notice")
            packaging.copy_formula_notices("opus", prefix, root / "licenses/native/opus")
            self.assertEqual(sorted(path.name for path in (root / "licenses/native/opus").iterdir()), ["COPYING"])
            bare = root / "bare"
            bare.mkdir()
            (bare / "README").write_text("no licence here")
            with self.assertRaisesRegex(RuntimeError, "no licence file"):
                packaging.copy_formula_notices("bare", bare, root / "licenses/native/bare")
            self.assertFalse((root / "licenses/native/bare").exists())

    def test_bundled_libraries_are_traced_through_each_other_to_their_files(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary).resolve()
            keg = root / "Cellar/opus/1.5.2/lib"
            keg.mkdir(parents=True)
            (keg / "libopus.0.dylib").touch()
            (root / "opt").mkdir()
            (root / "opt/opus").symlink_to(root / "Cellar/opus/1.5.2")
            ffmpeg = root / "ffmpeg/lib"
            ffmpeg.mkdir(parents=True)
            (ffmpeg / "libavcodec.62.28.100.dylib").touch()
            (ffmpeg / "libavcodec.62.dylib").symlink_to("libavcodec.62.28.100.dylib")
            (ffmpeg / "libavutil.60.dylib").touch()
            program = root / "codec"
            entry = " (compatibility version 1.0.0, current version 1.0.0)"
            listings = {
                program: [ffmpeg / "libavcodec.62.dylib", "/usr/lib/libSystem.B.dylib"],
                # Each dylib lists its own install name first.
                ffmpeg / "libavcodec.62.28.100.dylib": [ffmpeg / "libavcodec.62.dylib", ffmpeg / "libavutil.60.dylib",
                                                        root / "opt/opus/lib/libopus.0.dylib",
                                                        "/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation"],
                ffmpeg / "libavutil.60.dylib": [ffmpeg / "libavutil.60.dylib"],
                keg / "libopus.0.dylib": [root / "opt/opus/lib/libopus.0.dylib"],
            }

            def otool(*arguments, capture=False, env=None):
                self.assertEqual(arguments[0], "otool")
                return f"{arguments[-1]}:\n" + "".join(f"\t{line}{entry}\n" for line in listings[Path(arguments[-1])])

            with patch.object(packaging, "run", side_effect=otool):
                libraries = packaging.linked_libraries([program])
            self.assertEqual(libraries, {"libavcodec.62.28.100.dylib": ffmpeg / "libavcodec.62.28.100.dylib",
                                         "libavutil.60.dylib": ffmpeg / "libavutil.60.dylib",
                                         "libopus.0.dylib": keg / "libopus.0.dylib"})
            self.assertEqual(packaging.library_formulas(libraries, root / "Cellar"), {"opus"})

            listings[program] = ["@rpath/libavcodec.62.dylib"]
            with patch.object(packaging, "run", side_effect=otool), self.assertRaisesRegex(RuntimeError, "cannot be traced"):
                packaging.linked_libraries([program])

    def test_a_bundled_library_no_notice_covers_fails(self):
        cellar = Path("/opt/homebrew/Cellar")
        self.assertEqual(packaging.library_formulas({
            "libavformat.62.dylib": Path("/prefix/lib/libavformat.62.3.100.dylib"),
            "libvpx.12.dylib": cellar / "libvpx/1.16.0/lib/libvpx.12.dylib",
            "libx264.165.dylib": cellar / "x264/r3222/lib/libx264.165.dylib",
        }, cellar), {"libvpx", "x264"})
        with self.assertRaisesRegex(RuntimeError, "no notice covers it"):
            packaging.library_formulas({"libfoo.1.dylib": Path("/usr/local/lib/libfoo.1.dylib")}, cellar)

    def test_frameworks_must_hold_exactly_the_traced_libraries(self):
        with tempfile.TemporaryDirectory() as temporary:
            frameworks = Path(temporary) / "Frameworks"
            traced = {"libopus.0.dylib": Path("/opus")}
            with self.assertRaises(RuntimeError):
                packaging.check_bundled(frameworks, traced)
            packaging.check_bundled(frameworks, {})
            frameworks.mkdir()
            (frameworks / "libopus.0.dylib").touch()
            packaging.check_bundled(frameworks, traced)
            (frameworks / "libextra.dylib").touch()
            with self.assertRaisesRegex(RuntimeError, "libextra.dylib"):
                packaging.check_bundled(frameworks, traced)

    def test_a_required_formula_that_is_not_bundled_fails(self):
        with tempfile.TemporaryDirectory() as temporary, patch.object(packaging, "run") as run:
            with self.assertRaisesRegex(RuntimeError, "libvpx"):
                packaging.collect_formula_notices(Path(temporary), {"opus"}, required=("opus", "libvpx"))
            packaging.collect_formula_notices(Path(temporary), set())
            run.assert_not_called()
            self.assertEqual(list(Path(temporary).iterdir()), [])

    def test_reads_modern_and_legacy_minimum_os_versions(self):
        self.assertEqual(packaging.minimum_version(
            "Load command 1\n      cmd LC_BUILD_VERSION\n platform 1\n    minos 14.5\n      sdk 15.0\n"
        ), (14, 5))
        self.assertEqual(packaging.minimum_version(
            "Load command 1\n      cmd LC_VERSION_MIN_MACOSX\n  version 10.15\n      sdk 14.0\n"
        ), (10, 15))

    def test_unknown_minimum_os_fails_instead_of_claiming_compatibility(self):
        with self.assertRaises(RuntimeError):
            packaging.minimum_version("Load command 1\n      cmd LC_UUID\n")

    def test_only_system_and_present_bundled_dependencies_are_accepted(self):
        with tempfile.TemporaryDirectory() as directory:
            contents = Path(directory) / "Celesta.app/Contents"
            frameworks = contents / "Frameworks"
            frameworks.mkdir(parents=True)
            # POSIX resolves `MacOS/..` only when MacOS exists, as in a bundle.
            (contents / "MacOS").mkdir()
            (frameworks / "libavcodec.62.dylib").touch()
            binary = contents / "MacOS/Celesta"
            packaging.validate_dependencies(binary, contents, "Celesta:\n"
                "\t/usr/lib/libSystem.B.dylib (compatibility version 1.0.0, current version 1.0.0)\n"
                "\t@executable_path/../Frameworks/libavcodec.62.dylib (compatibility version 1.0.0, current version 1.0.0)\n")
            for dependency in ("/opt/homebrew/lib/libavcodec.62.dylib", "@rpath/libavcodec.62.dylib",
                               "@executable_path/../Frameworks/missing.dylib", "@loader_path/../../../outside.dylib"):
                with self.subTest(dependency=dependency), self.assertRaises(RuntimeError):
                    packaging.validate_dependencies(binary, contents,
                        f"Celesta:\n\t{dependency} (compatibility version 1.0.0, current version 1.0.0)\n")

    def test_helpers_resolve_executable_relative_libraries_from_their_own_directory(self):
        with tempfile.TemporaryDirectory() as directory:
            contents = Path(directory) / "Celesta.app/Contents"
            (contents / "Helpers").mkdir(parents=True)
            (contents / "Helpers/libhelper.dylib").touch()
            packaging.validate_dependencies(contents / "Helpers/node", contents,
                "node:\n\t@executable_path/libhelper.dylib (compatibility version 1.0.0, current version 1.0.0)\n")

    def test_plugin_libraries_resolve_from_the_plugin_program_folder(self):
        with tempfile.TemporaryDirectory() as directory:
            contents = Path(directory) / "Celesta.app/Contents"
            plugin = contents / "Resources/PlugIns/ffmpeg"
            (plugin / "Frameworks").mkdir(parents=True)
            (plugin / "bin/macos-aarch64").mkdir(parents=True)
            (plugin / "celesta-plugin.json").write_text(json.dumps(
                {"executable": {"macos-aarch64": "bin/macos-aarch64/celesta-codec-ffmpeg"}}))
            (plugin / "Frameworks/libavcodec.62.dylib").touch()
            (plugin / "Frameworks/libx264.dylib").touch()
            program = plugin / "bin/macos-aarch64/celesta-codec-ffmpeg"
            self.assertEqual(packaging.plugin_program(plugin), program)
            packaging.validate_dependencies(program, contents, "celesta-codec-ffmpeg:\n"
                "\t@executable_path/../../Frameworks/libavcodec.62.dylib (compatibility version 1.0.0, current version 1.0.0)\n")
            library = plugin / "Frameworks/libavcodec.62.dylib"
            packaging.validate_dependencies(library, contents, "libavcodec.62.dylib:\n"
                "\t@executable_path/../../Frameworks/libx264.dylib (compatibility version 1.0.0, current version 1.0.0)\n")
            with self.assertRaises(RuntimeError):
                packaging.validate_dependencies(library, contents, "libavcodec.62.dylib:\n"
                    "\t@executable_path/../Frameworks/libx264.dylib (compatibility version 1.0.0, current version 1.0.0)\n")

    def test_the_plugins_workspace_contributes_what_the_bundled_plugins_ship(self):
        def package(name):
            return {"id": f"registry+{name}#1.0.0", "name": name, "version": "1.0.0"}

        def node(name, *deps):
            return {"id": f"registry+{name}#1.0.0", "deps": [
                {"pkg": f"registry+{dependency}#1.0.0", "dep_kinds": [{"kind": kind, "target": None}
                                                                        for kind in kinds]}
                for dependency, *kinds in deps]}

        names = ["celesta-codec-ffmpeg-x264", "celesta-codec-ffmpeg", "ez-ffmpeg", "ffmpeg-sys-next", "bindgen", "tempfile",
                 "celesta-codec-avfoundation", "objc2-video-toolbox", "objc2", "criterion",
                 "celesta-plugin-vrm", "gltf", "rayon"]
        metadata = {
            "packages": [package(name) for name in names],
            "workspace_members": [package(name)["id"] for name in
                                  ("celesta-codec-ffmpeg", "celesta-codec-ffmpeg-x264", "celesta-codec-avfoundation", "celesta-plugin-vrm")],
            "resolve": {"nodes": [
                node("celesta-codec-ffmpeg-x264", ("celesta-codec-ffmpeg", None)),
                node("celesta-codec-ffmpeg", ("ez-ffmpeg", None), ("ffmpeg-sys-next", None),
                     ("tempfile", "dev"), ("rayon", None, "dev")),
                node("ez-ffmpeg", ("ffmpeg-sys-next", None)),
                node("ffmpeg-sys-next", ("bindgen", "build")),
                node("bindgen"), node("tempfile"), node("rayon"),
                node("celesta-codec-avfoundation", ("objc2-video-toolbox", None), ("criterion", "dev")),
                node("objc2-video-toolbox", ("objc2", None)),
                node("objc2"), node("criterion"),
                node("celesta-plugin-vrm", ("gltf", None), ("rayon", None)),
                node("gltf"),
            ]},
        }
        # Build dependencies stay listed; a dependency a bundled plugin has
        # only for its tests is not shipped, and neither is another plugin's.
        self.assertEqual(sorted(crate["name"] for crate in packaging.bundled_packages(metadata)),
                         ["bindgen", "celesta-codec-avfoundation", "celesta-codec-ffmpeg", "ez-ffmpeg",
                          "ffmpeg-sys-next", "objc2", "objc2-video-toolbox", "rayon"])

    def test_a_plugins_workspace_without_a_bundled_plugin_fails(self):
        def member(name):
            return {"id": f"registry+{name}#1.0.0", "name": name, "version": "1.0.0"}

        for present in ("celesta-codec-ffmpeg", "celesta-codec-avfoundation"):
            package = member(present)
            with self.assertRaises(RuntimeError, msg=f"only {present}"):
                packaging.bundled_packages({"packages": [package], "workspace_members": [package["id"]],
                                            "resolve": {"nodes": [{"id": package["id"], "deps": []}]}})
        with self.assertRaises(RuntimeError):
            packaging.bundled_packages({"packages": [], "workspace_members": [], "resolve": {"nodes": []}})

    def test_a_plugin_program_is_the_one_executable_its_manifest_names(self):
        with tempfile.TemporaryDirectory() as directory:
            plugin = Path(directory)
            for executable in ({}, {"macos-aarch64": "bin/a", "macos-x86_64": "bin/b"}):
                with self.subTest(executable=executable), self.assertRaises(RuntimeError):
                    (plugin / "celesta-plugin.json").write_text(json.dumps({"executable": executable}))
                    packaging.plugin_program(plugin)

    def test_the_app_icon_names_only_images_it_carries(self):
        document = json.loads((packaging.APP_ICON / "icon.json").read_text())
        images = [layer["image-name"] for group in document["groups"] for layer in group["layers"]]
        self.assertTrue(images)
        for image in images:
            self.assertTrue((packaging.APP_ICON / "Assets" / image).is_file(), image)

    def test_actool_icon_outputs_are_installed_with_their_info_plist_keys(self):
        with tempfile.TemporaryDirectory() as directory:
            compiled, resources = Path(directory) / "icon", Path(directory) / "Resources"
            compiled.mkdir()
            resources.mkdir()
            partial = compiled / "partial.plist"

            def outputs(keys, files):
                for path in compiled.iterdir():
                    path.unlink()
                for name in files:
                    (compiled / name).write_bytes(b"x")
                partial.write_bytes(plistlib.dumps(keys))

            both = {"CFBundleIconName": "AppIcon", "CFBundleIconFile": "AppIcon"}
            outputs(both, ["Assets.car", "AppIcon.icns"])
            self.assertEqual(packaging.install_app_icon(compiled, partial, "AppIcon", resources, (11, 0)), both)
            self.assertEqual(sorted(path.name for path in resources.iterdir()), ["AppIcon.icns", "Assets.car"])

            # macOS 26 and later read Assets.car alone.
            outputs({"CFBundleIconName": "AppIcon"}, ["Assets.car"])
            self.assertEqual(packaging.install_app_icon(compiled, partial, "AppIcon", resources, (26, 0)),
                             {"CFBundleIconName": "AppIcon"})
            # An earlier release needs the .icns, and every release Assets.car.
            with self.assertRaisesRegex(RuntimeError, "no .icns"):
                packaging.install_app_icon(compiled, partial, "AppIcon", resources, (11, 0))
            outputs(both, ["AppIcon.icns"])
            with self.assertRaisesRegex(RuntimeError, "Assets.car"):
                packaging.install_app_icon(compiled, partial, "AppIcon", resources, (11, 0))


    def test_the_dmg_icons_sit_where_the_background_draws_them(self):
        macos = packaging.ROOT / "packaging/macos"
        settings = {"defines": {"app": "/stage/Celesta.app", "background": "background.png"}}
        exec((macos / "dmg-settings.py").read_text(), settings)
        artwork = (macos / "artwork.swift").read_text()

        def constant(name):
            return float(re.search(rf"^let {name}: CGFloat = ([\d.]+)$", artwork, re.M)[1])

        def window(dimension):
            return float(re.search(rf"^let windowSize = NSSize\(.*{dimension}: ([\d.]+)", artwork, re.M)[1])

        y = constant("iconCenterY")
        self.assertEqual(settings["icon_locations"], {"Celesta.app": (constant("appCenterX"), y),
                                                      "Applications": (constant("applicationsCenterX"), y)})
        self.assertEqual(settings["files"], ["/stage/Celesta.app"])
        # Without an .icns the volume keeps the default icon.
        self.assertIsNone(settings["icon"])
        (width, height) = settings["window_rect"][1]
        self.assertEqual(width, window("width"))
        # The frame includes the title bar; the background must cover the rest.
        self.assertGreaterEqual(window("height"), height)


    def test_the_dmgbuild_venv_is_made_again_only_when_stale_or_broken(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            requirements = root / "packaging/macos/dmgbuild-requirements.txt"
            requirements.parent.mkdir(parents=True)
            requirements.write_text("dmgbuild==2.0.0")
            venv = root / "target/package-tools/dmgbuild"

            def fake_run(*arguments, **_):
                if arguments[1:3] == ("-m", "venv"):
                    (venv / "bin").mkdir(parents=True)
                    (venv / "bin/python3").touch()

            def make_venv():
                with patch.object(packaging, "ROOT", root), patch.object(packaging, "run", side_effect=fake_run) as run:
                    self.assertEqual(packaging.dmgbuild_python(), venv / "bin/python3")
                return [call.args[1:3] for call in run.call_args_list]

            self.assertEqual(make_venv(), [("-m", "venv"), ("-m", "pip")])
            self.assertEqual(make_venv(), [])
            requirements.write_text("dmgbuild==2.0.1")
            self.assertEqual(make_venv(), [("-m", "venv"), ("-m", "pip")])
            # The Python the venv links to was removed; the requirements still match.
            (venv / "bin/python3").unlink()
            (venv / "bin/python3").symlink_to(root / "removed-python")
            self.assertEqual(make_venv(), [("-m", "venv"), ("-m", "pip")])


class MacCliArchiveTests(unittest.TestCase):
    def test_cli_archive_name(self):
        self.assertEqual(cli_packaging.cli_archive_name("0.12.0", "arm64"), "Celesta-0.12.0-macos-arm64-cli")
        self.assertEqual(cli_packaging.cli_archive_name("0.12.0-alpha.1", "arm64"),
                         "Celesta-0.12.0-alpha.1-macos-arm64-cli")

    def test_a_plugin_librarys_own_rpath_id_is_not_a_dependency(self):
        with tempfile.TemporaryDirectory() as directory:
            install = Path(directory) / "Celesta-0.12.0-macos-arm64-cli"
            plugin = install / "lib/celesta/plugins/ffmpeg"
            (plugin / "Frameworks").mkdir(parents=True)
            (plugin / "bin/macos-aarch64").mkdir(parents=True)
            (plugin / "celesta-plugin.json").write_text(json.dumps(
                {"executable": {"macos-aarch64": "bin/macos-aarch64/celesta-codec-ffmpeg"}}))
            library = plugin / "Frameworks/libavcodec.62.dylib"
            library.touch()
            (plugin / "Frameworks/libvpx.12.dylib").touch()
            own_id = "@rpath/libavcodec.62.dylib"
            listing = (f"{library}:\n"
                       f"\t{own_id} (compatibility version 62.0.0, current version 62.28.104)\n"
                       "\t@executable_path/../../Frameworks/libvpx.12.dylib (compatibility version 1.0.0)\n"
                       "\t/usr/lib/libSystem.B.dylib (compatibility version 1.0.0, current version 1351.0.0)\n")
            packaging.validate_dependencies(library, install, cli_packaging.dependency_listing(listing, own_id))
            # An @rpath entry after the ID is a real dependency, still refused.
            linked = listing + "\t@rpath/libx264.dylib (compatibility version 1.0.0)\n"
            with self.assertRaisesRegex(RuntimeError, "libx264"):
                packaging.validate_dependencies(library, install, cli_packaging.dependency_listing(linked, own_id))
            # Only an entry that is the library's ID is dropped.
            with self.assertRaisesRegex(RuntimeError, "libavcodec"):
                cli_packaging.dependency_listing(listing, "@rpath/libother.dylib")
            program_listing = "celesta:\n\t/usr/lib/libSystem.B.dylib (compatibility version 1.0.0)\n"
            self.assertEqual(cli_packaging.dependency_listing(program_listing, None), program_listing)

    def test_cli_programs_link_only_system_libraries(self):
        binary = Path("Celesta-0.12.0-macos-arm64-cli/bin/celesta")
        cli_packaging.check_system_only(binary, (
            f"{binary}:\n"
            "\t/usr/lib/libSystem.B.dylib (compatibility version 1.0.0, current version 1351.0.0)\n"
            "\t/System/Library/Frameworks/Metal.framework/Versions/A/Metal (compatibility version 1.0.0)\n"
        ))
        for dependency in ("/opt/homebrew/lib/libvpx.11.dylib", "@executable_path/../Frameworks/libvpx.11.dylib",
                           "@rpath/libfoo.dylib"):
            with self.subTest(dependency=dependency), self.assertRaisesRegex(RuntimeError, "celesta"):
                cli_packaging.check_system_only(binary, f"{binary}:\n\t{dependency} (compatibility version 1.0.0)\n")

    def test_homebrew_leaves_the_archive_signatures_alone(self):
        # Homebrew rewrites, and re-signs ad hoc, any dylib ID that is not
        # @rpath (with the formula's preserve_rpath) and any absolute rpath.
        library = Path("lib/celesta/plugins/ffmpeg/Frameworks/libvpx.12.dylib")
        cli_packaging.check_homebrew_keeps(library, "@rpath/libvpx.12.dylib", ["@loader_path/."])
        cli_packaging.check_homebrew_keeps(Path("bin/celesta"), None, [])
        with self.assertRaisesRegex(RuntimeError, "libvpx"):
            cli_packaging.check_homebrew_keeps(library, "@executable_path/../../Frameworks/libvpx.12.dylib", [])
        with self.assertRaisesRegex(RuntimeError, "/opt/homebrew/lib"):
            cli_packaging.check_homebrew_keeps(Path("bin/celesta"), None, ["/opt/homebrew/lib"])
        self.assertEqual(cli_packaging.homebrew_install_id(library), "@rpath/libvpx.12.dylib")

    def test_the_formula_minimum_covers_the_programs(self):
        cli_packaging.check_minimum_macos((15, 0))
        cli_packaging.check_minimum_macos((26, 0))
        with self.assertRaisesRegex(RuntimeError, "26.1"):
            cli_packaging.check_minimum_macos((26, 1))


if __name__ == "__main__":
    unittest.main()
