"""Compatibility at the product-name boundary, without touching personal files."""
import importlib.util
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
from trajcli_compat import application_directory, environment
import font_companion
import trajcli_sync


class RenameTests(unittest.TestCase):
    def test_existing_preferences_are_reused_without_moving_files(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            self.assertEqual(application_directory(root), root / "trajcli")
            legacy = root / "proteinview"
            legacy.mkdir()
            (legacy / "keyboard.json").write_text('{"layout":"swiss"}')
            self.assertEqual(application_directory(root), legacy)
            with patch.dict(os.environ, {"XDG_CONFIG_HOME": str(root)}):
                self.assertEqual(trajcli_sync.config_path(), legacy / "sync.json")
            self.assertFalse((root / "trajcli").exists())
            (root / "trajcli").mkdir()
            self.assertEqual(application_directory(root), root / "trajcli")
            self.assertEqual((legacy / "keyboard.json").read_text(), '{"layout":"swiss"}')

    def test_new_environment_variables_override_old_ones_including_empty_values(self):
        values = {"PROTEINVIEW_FFMPEG": "old", "TRAJCLI_FFMPEG": "new"}
        self.assertEqual(environment("TRAJCLI_FFMPEG", environ=values), "new")
        del values["TRAJCLI_FFMPEG"]
        self.assertEqual(environment("TRAJCLI_FFMPEG", environ=values), "old")
        values["TRAJCLI_FFMPEG"] = ""
        self.assertEqual(environment("TRAJCLI_FFMPEG", environ=values), "")

    def test_companion_supports_active_old_and_new_titles(self):
        for name in ("ProteinView", "TrajCLI"):
            self.assertEqual(font_companion.presence(f"{name} · Braille · 05:27"), ("Braille", 327))
            self.assertIsNone(font_companion.presence(f"{name} · arbitrary command · 05:27"))

    def test_existing_font_size_and_service_identity_survive_upgrade(self):
        with tempfile.TemporaryDirectory() as temporary:
            home = Path(temporary)
            legacy = home / "Library/Application Support/ProteinView/terminal-helper"
            legacy.mkdir(parents=True)
            (legacy / "font-settings.json").write_text('{"font_size":10}')
            root, plist = font_companion.locations(home)
            self.assertEqual(root, legacy)
            self.assertEqual(font_companion.read_font_size(root), 10)
            self.assertEqual(plist.name, "org.proteinview.font-companion.plist")
            self.assertFalse((home / "Library/Application Support/TrajCLI").exists())


if __name__ == "__main__":
    unittest.main()
