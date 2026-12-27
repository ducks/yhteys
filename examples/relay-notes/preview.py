"""Serve a local preview with an RSS feed whose links resolve on this machine."""
from datetime import datetime
from email.utils import format_datetime
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import shutil
import sys
import tempfile
import tomllib
import xml.etree.ElementTree as ET


def feed(publication, base):
    root = ET.Element("rss", version="2.0")
    channel = ET.SubElement(root, "channel")
    ET.SubElement(channel, "title").text = publication["name"]
    ET.SubElement(channel, "link").text = base
    ET.SubElement(channel, "description").text = publication["name"] + " · Local preview"
    for post in publication["resources"]:
        item = ET.SubElement(channel, "item")
        p = post["payload"]
        ET.SubElement(item, "title").text = p["title"]
        ET.SubElement(item, "description").text = p["abstract_text"]
        ET.SubElement(item, "link").text = base + post["path"]
        ET.SubElement(item, "pubDate").text = format_datetime(datetime.fromisoformat(p["published_at"]))
        ET.SubElement(item, "guid", isPermaLink="false").text = publication["id"] + "/" + p["id"]
    return ET.tostring(root, encoding="utf-8", xml_declaration=True)


def main(port):
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)/"site"
        shutil.copytree("build/site", folder)
        publication = tomllib.loads(Path("build/yhteys.toml").read_text())["publication"]
        handler = partial(SimpleHTTPRequestHandler, directory=folder)
        with ThreadingHTTPServer(("127.0.0.1", port), handler) as http:
            base = f"http://127.0.0.1:{http.server_port}/"
            (folder/"feed.xml").write_bytes(feed(publication, base))
            index = folder/"index.html"
            index.write_text(index.read_text().replace("</nav>", '<a href="feed.xml">RSS</a></nav>'))
            print(f"Journal {base}  RSS {base}feed.xml", flush=True)
            try:
                http.serve_forever()
            except KeyboardInterrupt:
                pass


if __name__ == "__main__":
    main(int(sys.argv[1]))
