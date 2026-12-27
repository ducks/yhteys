"""Exercise the real builder and Yhteys binary in temporary workspaces."""
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib
import unittest
import xml.etree.ElementTree as ET
from preview import feed

ROOT = Path(__file__).resolve().parent
BUILDER = ROOT/"target/debug/yhteys-test"
CLI = ROOT/"target/debug/yhteys"


class Blog(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.build = self.root/"build"
        shutil.copyfile("theme.css", self.root/"theme.css")
        (self.root/"blog.toml").write_text('id="test"\nname="A & B"\ntagline="Test"\nsequence=1\nbudget=500000\n')
        (self.root/"posts").mkdir()
        self.post = self.root/"posts/note.md"
        self.post.write_text('+++\nid="p_001"\ntitle="A < B"\npublished="2026-01-01T00:00:00Z"\nsummary="A & B"\n+++\n\nHello.\n')

    def compile(self):
        subprocess.run([BUILDER], check=True, cwd=self.root, capture_output=True)
        return tomllib.loads((self.build/"yhteys.toml").read_text())["publication"]

    def test_build_and_preview_feed(self):
        subprocess.run(["python3",ROOT/"new_post.py"],cwd=self.root,check=True,capture_output=True)
        publication = self.compile()
        self.assertEqual(len(publication["resources"]),1)
        index = self.build/"site/index.html"
        self.assertIn("A &lt; B", index.read_text())
        items = ET.fromstring(feed(publication,"http://127.0.0.1:8088/")).findall("channel/item")
        self.assertEqual(items[0].findtext("description"),"A & B")
        self.assertEqual(items[0].findtext("guid"),"test/p_001")
        self.post.rename(self.root/"posts/new-name.md")
        self.assertEqual(self.compile(),publication)

    def test_failure_preserves_previous_build(self):
        self.compile()
        page = self.build/"site/p_001.html"
        old = page.read_bytes()
        shutil.copyfile(self.post, self.root/"posts/conflict.md")
        with self.assertRaises(subprocess.CalledProcessError):
            self.compile()
        self.assertEqual(old,page.read_bytes())

    def test_signed_update(self):
        self.compile()
        def cli(*args):
            return subprocess.check_output([CLI,*args], text=True, cwd=self.build)
        cli("identity","init")
        def release():
            return json.loads(cli("manifest","build"))["release"]
        first = release()
        self.post.write_text(self.post.read_text().replace("A & B","Updated"))
        config = self.root/"blog.toml"
        config.write_text(config.read_text().replace("sequence=1","sequence=2"))
        self.compile()
        second = release()
        self.assertEqual(first["origin"],second["origin"])
        self.assertEqual(first["entries"][0]["path"],second["entries"][0]["path"])
        self.assertNotEqual(first["entries"][0]["revision"],second["entries"][0]["revision"])
        self.assertTrue(json.loads(cli("publish","--target","preview","--dry-run"))["dry_run"])


if __name__ == "__main__":
    unittest.main()
