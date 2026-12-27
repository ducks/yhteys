"""Static prebuild adapter. Input is the verified Yhteys collection output."""
from html import escape
import json
from pathlib import Path
from urllib.parse import urlsplit


def render(items):
    page = """<!doctype html><html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width"><title>Field exchange</title>
<style>body{margin:8vh auto;background:#16151e;color:#f8f3ff;max-width:42rem;
padding:1rem;font:1.1rem/1.55 system-ui}article{border-top:1px solid #666479;
padding:1.4rem 0;overflow-wrap:anywhere}a,small{color:#cebaff}h2{margin:.35em 0}
code{color:#abdacf;font-size:.88rem}</style><main><h1>Field exchange</h1>"""
    for row in items:
        payload = row["payload"]
        page += f'<article><small>{escape(row["name"])} · {escape(payload["published_at"][:10])}</small>'
        page += f'<h2>{escape(payload["title"])}</h2><p>{escape(payload["abstract_text"])}</p>'
        for loc in row["locations"]:
            if loc["transport"] == "https":
                assert urlsplit(loc["url"]).scheme == "https"
                page += f'<a href="{escape(loc["url"])}">Read on HTTPS</a><br>'
            else:
                page += f'<code>Freenet · {escape(loc["contract"])}/{escape(loc["path"])}</code>'
        page += f'<footer><small>{escape(row["origin"]["publisher"])}</small></footer></article>'
    return page + "</main></html>"


if __name__ == "__main__":
    data = json.loads(Path("dist-data/collections/everything.json").read_text())
    Path("index.html").write_text(render(data["items"]))
