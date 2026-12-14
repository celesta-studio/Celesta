"""Checks for the Homebrew tap update the release workflow runs."""

import copy
import json
import importlib.util
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).with_name("update-homebrew-tap.py")
spec = importlib.util.spec_from_file_location("update_homebrew_tap", SCRIPT)
tap = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tap)

DMG, MACOS, LINUX = "a" * 64, "b" * 64, "c" * 64
CASK = '''cask "celesta" do
  version "0.11.0"
  sha256 "81ef16573ba407adb70c5af6b2ce9a0be402747283a77c97d222a8986e1f0cf6"

  url "https://github.com/celesta-studio/Celesta/releases/download/v#{version}/Celesta-#{version}-macos-arm64.dmg"
  app "Celesta.app"
end
'''

FORMULA = '''class CelestaCli < Formula
  desc "Command-line renderer for Celesta's code-first video compositions"
  version "0.11.0"

  on_macos do
    on_arm do
      url "https://github.com/celesta-studio/Celesta/releases/download/v#{version}/Celesta-#{version}-macos-arm64-cli.tar.gz"
      sha256 "1111111111111111111111111111111111111111111111111111111111111111"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/celesta-studio/Celesta/releases/download/v#{version}/Celesta-#{version}-linux-x64.tar.gz"
      sha256 "2222222222222222222222222222222222222222222222222222222222222222"
    end
  end

  preserve_rpath
end
'''
OLD_MACOS, OLD_LINUX = "1111111111111111111111111111111111111111111111111111111111111111", "2222222222222222222222222222222222222222222222222222222222222222"


def updated_cask():
    return CASK.replace('"0.11.0"', '"0.12.0"').replace(
        "81ef16573ba407adb70c5af6b2ce9a0be402747283a77c97d222a8986e1f0cf6", DMG)


def updated_formula():
    return FORMULA.replace('"0.11.0"', '"0.12.0"').replace(OLD_MACOS, MACOS).replace(OLD_LINUX, LINUX)


def release(version="0.12.0"):
    def asset(name, digest):
        return {"name": name, "state": "uploaded", "digest": f"sha256:{digest}"}
    return {"draft": False, "prerelease": "-" in version, "assets": [
        asset(f"Celesta-{version}-macos-arm64.dmg", DMG),
        asset(f"Celesta-{version}-macos-arm64-cli.tar.gz", MACOS),
        asset(f"Celesta-{version}-linux-x64.tar.gz", LINUX),
        asset(f"Celesta-{version}-windows-x64-cli.zip", "d" * 64),
    ]}


class DigestTests(unittest.TestCase):
    def test_reads_the_three_assets(self):
        self.assertEqual(tap.release_digests(release(), "0.12.0"),
                         {"dmg": DMG, "macos-cli": MACOS, "linux-cli": LINUX})

    def test_refuses_anything_but_one_uploaded_asset_with_a_digest_in_a_stable_release(self):
        def broken(change):
            data = copy.deepcopy(release())
            change(data)
            return data
        cases = {
            "draft": broken(lambda data: data.update(draft=True)),
            "prerelease": broken(lambda data: data.update(prerelease=True)),
            "missing": broken(lambda data: data["assets"].pop(1)),
            "duplicate": broken(lambda data: data["assets"].append(dict(data["assets"][2]))),
            "incomplete": broken(lambda data: data["assets"][0].update(state="starter")),
            "invalid": broken(lambda data: data["assets"][1].update(digest="sha256:XYZ")),
            "no digest": broken(lambda data: data["assets"][2].update(digest=None)),
        }
        for name, data in cases.items():
            with self.subTest(name), self.assertRaises(SystemExit):
                tap.release_digests(data, "0.12.0")

    def test_reads_a_pre_release_marked_as_one(self):
        self.assertEqual(tap.release_digests(release("0.12.0-beta.1"), "0.12.0-beta.1"),
                         {"dmg": DMG, "macos-cli": MACOS, "linux-cli": LINUX})
        unmarked = release("0.12.0-beta.1")
        unmarked["prerelease"] = False
        with self.assertRaises(SystemExit):
            tap.release_digests(unmarked, "0.12.0-beta.1")


class VersionTests(unittest.TestCase):
    def test_orders_versions_as_semver_does(self):
        ordered = ["0.11.0", "0.12.0-alpha", "0.12.0-alpha.1", "0.12.0-alpha.beta", "0.12.0-beta.1",
                   "0.12.0-beta.2", "0.12.0-beta.11", "0.12.0-rc.1", "0.12.0", "0.12.1", "1.0.0"]
        self.assertEqual(sorted(reversed(ordered), key=tap.version_key), ordered)


class CaskTests(unittest.TestCase):
    def test_a_newer_release_changes_only_the_two_stanzas(self):
        updated = tap.update_cask(CASK, "0.12.0", DMG)
        self.assertEqual(updated, CASK.replace('"0.11.0"', '"0.12.0"').replace(
            "81ef16573ba407adb70c5af6b2ce9a0be402747283a77c97d222a8986e1f0cf6", DMG))

    def test_an_equal_or_older_release_leaves_it(self):
        self.assertIsNone(tap.update_cask(CASK, "0.10.0", DMG))
        same = tap.update_cask(CASK, "0.11.0", "81ef16573ba407adb70c5af6b2ce9a0be402747283a77c97d222a8986e1f0cf6")
        self.assertIsNone(same)

    def test_a_pre_release_replaces_and_follows_versions(self):
        beta = tap.update_cask(CASK, "0.12.0-beta.1", DMG)
        self.assertIn('  version "0.12.0-beta.1"\n', beta)
        self.assertIsNone(tap.update_cask(beta, "0.11.1", "e" * 64))
        self.assertIn('  version "0.12.0"\n', tap.update_cask(beta, "0.12.0", "e" * 64))

    def test_a_malformed_cask_fails(self):
        with self.assertRaises(SystemExit):
            tap.update_cask(CASK.replace('  version "0.11.0"\n', ""), "0.12.0", DMG)


class FormulaTests(unittest.TestCase):
    def test_a_newer_release_changes_the_version_and_each_systems_digest(self):
        self.assertEqual(tap.update_formula(FORMULA, "0.12.0", MACOS, LINUX), updated_formula())

    def test_an_equal_or_older_release_leaves_it(self):
        self.assertIsNone(tap.update_formula(FORMULA, "0.10.0", MACOS, LINUX))
        self.assertIsNone(tap.update_formula(FORMULA, "0.11.0", OLD_MACOS, OLD_LINUX))

    def test_a_formula_without_one_digest_per_archive_fails(self):
        for broken in (FORMULA.replace('  version "0.11.0"\n', ""),
                       FORMULA.replace("-linux-x64.tar.gz", "-linux-arm64.tar.gz"),
                       FORMULA.replace(f'      sha256 "{OLD_MACOS}"\n', ""),
                       # A third archive would keep its old digest under the new version.
                       FORMULA.replace("  on_linux do\n", "  on_linux do\n    on_arm do\n"
                                       '      url "https://example.com/v#{version}/Celesta-#{version}-linux-arm64.tar.gz"\n'
                                       f'      sha256 "{"3" * 64}"\n    end\n\n')):
            with self.subTest(broken=broken), self.assertRaises(SystemExit):
                tap.update_formula(broken, "0.12.0", MACOS, LINUX)

    def _tap(self, directory, formula=FORMULA, beta=True):
        root = Path(directory)
        (root / "Casks").mkdir()
        (root / "Formula").mkdir()
        (root / "Casks/celesta.rb").write_text(CASK, encoding="utf-8")
        if formula is not None:
            (root / "Formula/celesta-cli.rb").write_text(formula, encoding="utf-8")
        if beta:
            (root / "Casks/celesta@beta.rb").write_text(CASK.replace('"celesta"', '"celesta@beta"'), encoding="utf-8")
            (root / "Formula/celesta-cli@beta.rb").write_text(
                FORMULA.replace("CelestaCli ", "CelestaCliATBeta "), encoding="utf-8")
        return root

    def _versions(self, root):
        return {path: tap.current_version((root / path).read_text(encoding="utf-8"), path)
                for path in (tap.CASK, tap.FORMULA, tap.BETA_CASK, tap.BETA_FORMULA)}

    def test_the_tap_is_updated_and_never_downgraded(self):
        digests = {"dmg": DMG, "macos-cli": MACOS, "linux-cli": LINUX}
        with tempfile.TemporaryDirectory() as directory:
            root = self._tap(directory)
            self.assertEqual(tap.update_tap(root, "0.12.0", digests), [
                "Casks/celesta.rb", "Casks/celesta@beta.rb", "Formula/celesta-cli.rb", "Formula/celesta-cli@beta.rb"])
            self.assertEqual((root / "Casks/celesta.rb").read_text(encoding="utf-8"), updated_cask())
            formula = (root / "Formula/celesta-cli.rb").read_text(encoding="utf-8")
            self.assertEqual(formula, updated_formula())
            self.assertEqual(tap.update_tap(root, "0.12.0", digests), [])
            self.assertEqual(tap.update_tap(root, "0.11.5", {key: "e" * 64 for key in digests}), [])
            self.assertEqual((root / "Formula/celesta-cli.rb").read_text(encoding="utf-8"), formula)

    def test_a_tap_without_the_formula_fails_and_changes_nothing(self):
        with tempfile.TemporaryDirectory() as directory:
            root = self._tap(directory, formula=None)
            with self.assertRaises(SystemExit):
                tap.update_tap(root, "0.12.0", {"dmg": DMG, "macos-cli": MACOS, "linux-cli": LINUX})
            self.assertEqual((root / "Casks/celesta.rb").read_text(encoding="utf-8"), CASK)

    def test_a_pre_release_moves_the_beta_channel_alone(self):
        digests = {"dmg": DMG, "macos-cli": MACOS, "linux-cli": LINUX}
        with tempfile.TemporaryDirectory() as directory:
            root = self._tap(directory)
            self.assertEqual(tap.update_tap(root, "0.12.0-beta.1", digests),
                             ["Casks/celesta@beta.rb", "Formula/celesta-cli@beta.rb"])
            self.assertEqual(self._versions(root), {
                tap.CASK: "0.11.0", tap.FORMULA: "0.11.0",
                tap.BETA_CASK: "0.12.0-beta.1", tap.BETA_FORMULA: "0.12.0-beta.1"})
            beta = (root / tap.BETA_FORMULA).read_text(encoding="utf-8")
            self.assertIn(f'sha256 "{MACOS}"', beta)
            self.assertIn(f'sha256 "{LINUX}"', beta)

    def test_a_stable_release_moves_the_beta_channel_only_forward(self):
        digests = {"dmg": DMG, "macos-cli": MACOS, "linux-cli": LINUX}
        with tempfile.TemporaryDirectory() as directory:
            root = self._tap(directory)
            tap.update_tap(root, "0.12.0-beta.1", digests)
            self.assertEqual(tap.update_tap(root, "0.11.1", digests), ["Casks/celesta.rb", "Formula/celesta-cli.rb"])
            self.assertEqual(self._versions(root)[tap.BETA_CASK], "0.12.0-beta.1")
            self.assertEqual(tap.update_tap(root, "0.12.0", digests), [
                "Casks/celesta.rb", "Casks/celesta@beta.rb", "Formula/celesta-cli.rb", "Formula/celesta-cli@beta.rb"])
            self.assertEqual(set(self._versions(root).values()), {"0.12.0"})

    def test_a_tap_without_a_beta_file_fails_and_changes_nothing(self):
        digests = {"dmg": DMG, "macos-cli": MACOS, "linux-cli": LINUX}
        for missing in (tap.BETA_CASK, tap.BETA_FORMULA):
            for version in ("0.12.0-beta.1", "0.12.0"):
                with self.subTest(missing=missing, version=version), tempfile.TemporaryDirectory() as directory:
                    root = self._tap(directory)
                    (root / missing).unlink()
                    with self.assertRaises(SystemExit):
                        tap.update_tap(root, version, digests)
                    self.assertEqual((root / "Casks/celesta.rb").read_text(encoding="utf-8"), CASK)
                    self.assertEqual((root / "Formula/celesta-cli.rb").read_text(encoding="utf-8"), FORMULA)

    def test_a_malformed_beta_file_changes_nothing(self):
        with tempfile.TemporaryDirectory() as directory:
            root = self._tap(directory)
            (root / tap.BETA_FORMULA).write_text("class CelestaCliATBeta < Formula\nend\n", encoding="utf-8")
            with self.assertRaises(SystemExit):
                tap.update_tap(root, "0.12.0", {"dmg": DMG, "macos-cli": MACOS, "linux-cli": LINUX})
            self.assertEqual((root / "Casks/celesta.rb").read_text(encoding="utf-8"), CASK)

    def test_a_malformed_formula_changes_nothing(self):
        with tempfile.TemporaryDirectory() as directory:
            root = self._tap(directory, formula="class CelestaCli < Formula\nend\n")
            with self.assertRaises(SystemExit):
                tap.update_tap(root, "0.12.0", {"dmg": DMG, "macos-cli": MACOS, "linux-cli": LINUX})
            self.assertEqual((root / "Casks/celesta.rb").read_text(encoding="utf-8"), CASK)


class CommandTests(unittest.TestCase):
    """The commands as the release workflow runs them."""

    def run_update(self, root, version="0.12.0"):
        return subprocess.run([sys.executable, "-B", SCRIPT, "update", root, version, DMG, MACOS, LINUX],
                              capture_output=True, text=True)

    def test_update_prints_each_changed_file(self):
        with tempfile.TemporaryDirectory() as directory:
            root = FormulaTests._tap(None, directory)
            result = self.run_update(root)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(result.stdout.splitlines(), [
                "Casks/celesta.rb", "Casks/celesta@beta.rb", "Formula/celesta-cli.rb", "Formula/celesta-cli@beta.rb"])
            # The positional digests land in their own files and blocks.
            self.assertEqual((root / "Casks/celesta.rb").read_text(encoding="utf-8"), updated_cask())
            self.assertEqual((root / "Formula/celesta-cli.rb").read_text(encoding="utf-8"), updated_formula())

    def test_update_fails_without_a_formula(self):
        with tempfile.TemporaryDirectory() as directory:
            root = FormulaTests._tap(None, directory, formula=None)
            result = self.run_update(root)
            self.assertNotEqual(result.returncode, 0)
            self.assertEqual(result.stdout, "")
            self.assertEqual((root / "Casks/celesta.rb").read_text(encoding="utf-8"), CASK)

    def run_script(self, *args):
        return subprocess.run([sys.executable, "-B", SCRIPT, *args], capture_output=True, text=True)

    def test_a_pre_release_updates_the_beta_files(self):
        with tempfile.TemporaryDirectory() as directory:
            root = FormulaTests._tap(None, directory)
            result = self.run_update(root, "0.12.0-beta.1")
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(result.stdout.splitlines(), ["Casks/celesta@beta.rb", "Formula/celesta-cli@beta.rb"])

    def test_digests_prints_output_lines(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "release.json"
            path.write_text(json.dumps(release("0.12.0-beta.1")), encoding="utf-8")
            result = self.run_script("digests", path, "0.12.0-beta.1")
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(result.stdout.splitlines(), [f"dmg={DMG}", f"macos-cli={MACOS}", f"linux-cli={LINUX}"])

    def test_refuses_a_malformed_version_or_digest(self):
        with tempfile.TemporaryDirectory() as directory:
            root = FormulaTests._tap(None, directory)
            for args in (("0.12.0-beta..1", DMG, MACOS, LINUX), ("v0.12.0", DMG, MACOS, LINUX),
                         ("0.12.0", DMG, "XYZ", LINUX)):
                with self.subTest(args=args):
                    self.assertEqual(self.run_script("update", root, *args).returncode, 2)


if __name__ == "__main__":
    unittest.main()
