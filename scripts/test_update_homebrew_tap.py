"""Checks for the Homebrew tap update the release workflow runs."""

import copy
import importlib.util
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

spec = importlib.util.spec_from_file_location("update_homebrew_tap", Path(__file__).with_name("update-homebrew-tap.py"))
tap = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tap)

ROOT = Path(__file__).resolve().parent.parent
TEMPLATE = (ROOT / "packaging/homebrew/celesta-cli.rb").read_text(encoding="utf-8")
DMG, MACOS, LINUX = "a" * 64, "b" * 64, "c" * 64
CASK = '''cask "celesta" do
  version "0.11.0"
  sha256 "81ef16573ba407adb70c5af6b2ce9a0be402747283a77c97d222a8986e1f0cf6"

  url "https://github.com/celesta-studio/Celesta/releases/download/v#{version}/Celesta-#{version}-macos-arm64.dmg"
  app "Celesta.app"
end
'''


def release(version="0.12.0"):
    def asset(name, digest):
        return {"name": name, "state": "uploaded", "digest": f"sha256:{digest}"}
    return {"draft": False, "prerelease": False, "assets": [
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


class CaskTests(unittest.TestCase):
    def test_a_newer_release_changes_only_the_two_stanzas(self):
        updated = tap.update_cask(CASK, "0.12.0", DMG)
        self.assertEqual(updated, CASK.replace('"0.11.0"', '"0.12.0"').replace(
            "81ef16573ba407adb70c5af6b2ce9a0be402747283a77c97d222a8986e1f0cf6", DMG))

    def test_an_equal_or_older_release_leaves_it(self):
        self.assertIsNone(tap.update_cask(CASK, "0.10.0", DMG))
        same = tap.update_cask(CASK, "0.11.0", "81ef16573ba407adb70c5af6b2ce9a0be402747283a77c97d222a8986e1f0cf6")
        self.assertIsNone(same)

    def test_a_malformed_cask_fails(self):
        with self.assertRaises(SystemExit):
            tap.update_cask(CASK.replace('  version "0.11.0"\n', ""), "0.12.0", DMG)


class FormulaTests(unittest.TestCase):
    def test_render_fills_every_placeholder(self):
        formula = tap.render_formula(TEMPLATE, "0.12.0", MACOS, LINUX)
        self.assertIn('version "0.12.0"', formula)
        self.assertIn(f'sha256 "{MACOS}"', formula)
        self.assertIn(f'sha256 "{LINUX}"', formula)
        self.assertIn("/v#{version}/Celesta-#{version}-macos-arm64-cli.tar.gz", formula)
        self.assertIn("/v#{version}/Celesta-#{version}-linux-x64.tar.gz", formula)
        self.assertNotIn("@", formula.replace("@celesta", ""))

    @unittest.skipUnless(shutil.which("ruby"), "ruby is not installed")
    def test_the_rendered_formula_is_valid_ruby(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "celesta-cli.rb"
            path.write_text(tap.render_formula(TEMPLATE, "0.12.0", MACOS, LINUX), encoding="utf-8")
            subprocess.run(["ruby", "-c", path], check=True, capture_output=True)

    def test_the_tap_gets_the_formula_and_is_never_downgraded(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "Casks").mkdir()
            (root / "Casks/celesta.rb").write_text(CASK, encoding="utf-8")
            digests = {"dmg": DMG, "macos-cli": MACOS, "linux-cli": LINUX}
            changed = tap.update_tap(root, "0.12.0", digests, TEMPLATE)
            self.assertEqual(changed, ["Casks/celesta.rb", "Formula/celesta-cli.rb"])
            formula = (root / "Formula/celesta-cli.rb").read_text(encoding="utf-8")
            self.assertIn('version "0.12.0"', formula)

            self.assertEqual(tap.update_tap(root, "0.12.0", digests, TEMPLATE), [])
            self.assertEqual(tap.update_tap(root, "0.11.5", {key: "e" * 64 for key in digests}, TEMPLATE), [])
            self.assertEqual((root / "Formula/celesta-cli.rb").read_text(encoding="utf-8"), formula)

    def test_a_malformed_formula_fails(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "Casks").mkdir()
            (root / "Casks/celesta.rb").write_text(CASK, encoding="utf-8")
            (root / "Formula").mkdir()
            (root / "Formula/celesta-cli.rb").write_text("class CelestaCli < Formula\nend\n", encoding="utf-8")
            with self.assertRaises(SystemExit):
                tap.update_tap(root, "0.12.0", {"dmg": DMG, "macos-cli": MACOS, "linux-cli": LINUX}, TEMPLATE)


if __name__ == "__main__":
    unittest.main()
