import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]/"examples/aggregator"))
from render import render


class Adapter(unittest.TestCase):
    def test_untrusted_text(self):
        r = json.loads(Path("specs/v0/examples/art.json").read_text())["release"]
        attack = '<script>alert("bad")</script>'
        payload = r["entries"][0]["payload"]
        payload["abstract_text"] = attack
        page = render([dict(name=attack, origin=r["origin"], payload=payload,
                            locations=[dict(transport="freenet", contract="test", path="index.html")])])
        self.assertNotIn("<script", page)
        self.assertIn("&lt;script&gt;", page)
        self.assertNotIn("href=", page)


if __name__ == "__main__":
    unittest.main()
