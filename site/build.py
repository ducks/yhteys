"""Build each page from a shared masthead, route table and HTML partial."""
from hashlib import sha256
from html import escape
import json
from pathlib import Path
import shutil

SITE = Path(__file__).resolve().parent
ROOT = SITE.parent
OUT = ROOT / 'dist/site'
CSS = (SITE / 'assets/site.css').read_bytes()
STYLESHEET = f'site-{sha256(CSS).hexdigest()[:12]}.css'
BASE = 'https://yhteys.getmoist.dev'
REPO = 'https://github.com/ducks/yhteys'

# Heading, description, next chapter. Insertion order determines the folio.
PAGES = {
    'home': ('Independent by design. Connected by choice.', 'Share signed metadata between independent websites at build time. Keep your own site, theme and deployment.', None),
    'how-it-works': ('How it works', 'Follow a ceramic bowl from Kiln Index to a collection that readers can rebuild offline.', 'getting-started'),
    'getting-started': ('Getting started', 'Run two publishers and an aggregator on your own machine with the Yhteys demo.', 'guides'),
    'guides': ('Guides', 'Choose a task, from running your first demo to checking a release signature.', 'examples'),
    'publishers': ('Publishers', 'Prepare a signed release from a static directory and keep your signing key private.', 'aggregators'),
    'aggregators': ('Aggregators', 'Combine verified publications, choose mirrors and recover from a failed sync.', 'protocol'),
    'protocol': ('Protocol', 'Inspect the fields, revision and Ed25519 signature of a native v0 manifest.', 'examples'),
    'examples': ('Relay Notes', 'Build a three-post Markdown blog and test how a fresh reader retrieves it after publisher shutdown.', 'guides'),
    '404': ('Connection lost.', 'The requested page could not be found. Return to Yhteys or browse the guides.', 'home'),
}
GUIDES = ['getting-started', 'publishers', 'aggregators', 'protocol']


def url(key):
    return {'home': '/', '404': '/404.html'}.get(key, f'/{key}/')


def link(current, key, label=None, style=''):
    active = ' aria-current="page"' if key == current else ''
    return f'<a class="{style}" href="{url(key)}"{active}>{label or PAGES[key][0]}</a>'


def render(key, number):
    title, description, following = PAGES[key]
    body = (SITE / 'pages' / f'{key}.html').read_text()
    fixture = json.loads((ROOT / 'specs/v0/examples/art.json').read_text())
    body = body.replace('{{manifest}}', escape(json.dumps(fixture, indent=2)))
    body = body.replace('{{publisher}}', fixture['release']['origin']['publisher'])
    body = body.replace('{{config}}', escape((ROOT / 'examples/art/yhteys.toml').read_text().strip()))
    body = body.replace('{{repo}}', REPO)
    if key == 'guides':
        body += '<ul class="tasks">' + ''.join(
            '<li>' + link(key, name, f'<strong>{PAGES[name][0]} →</strong>{PAGES[name][1]}') + '</li>'
            for name in GUIDES) + '</ul>'
    if following:
        chapter = '404' if key == '404' else f'{number:02d}'
        section = 'Field guide' if key in GUIDES else {'examples':'Examples', '404':'Error'}.get(key, 'Overview')
        next_link = link(key, following, ('Home' if following == 'home' else PAGES[following][0]) + ' →', 'next')
        body = f"""<article><small>{chapter} / {section}</small>
<h1>{title}</h1>{body}{next_link}</article>"""
    logo = link(key, 'home', '<img src="/assets/mark.svg" alt="">Yhteys', 'brand')
    nav = ' '.join(link(key, name, label) for name, label in [
        ('how-it-works', 'How it works'), ('guides', 'Guides'), ('examples', 'Examples')])
    footer = ' '.join(link(key, name) for name in GUIDES)
    return f"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title} · Yhteys</title>
<meta name="description" content="{description}">
<link rel="canonical" href="{BASE}{url(key)}">
<link rel="icon" href="/assets/mark.svg">
<link rel="preload" href="/assets/inter.ttf" as="font" type="font/ttf" crossorigin>
<script src="/assets/site.js"></script>
<link rel="stylesheet" href="/assets/{STYLESHEET}">
</head>
<body>
<div class="sheet">
<header>{logo}
<nav aria-label="Main">{nav} <a href="{REPO}">GitHub ↗</a></nav>
<button hidden id="theme" aria-label="Switch theme">
<svg viewBox="0 0 44 44" aria-hidden="true" fill="currentColor">
<path class="moon" d="M21 8a14 14 0 1 0 14 20A15 15 0 0 1 21 8"/>
<g class="sun"><circle cx="22" cy="22" r="10"/><path stroke="currentColor" stroke-width="2.5" d="M22 1v7m0 28v7M1 22h7m28 0h7M7 7l5 5m20 20 5 5M7 37l5-5m20-20 5-5"/></g>
</svg></button></header>
<main>{body}</main>
<footer><nav aria-label="Field guide">{footer}</nav></footer>
</div>
</body></html>
"""


if __name__ == '__main__':
    if OUT.exists():
        shutil.rmtree(OUT)
    (OUT / 'assets').mkdir(parents=True)
    for name in ['day.webp', 'night.webp', 'day-paper.png', 'night-paper.png',
                 'inter.ttf', 'OFL.txt', 'mark.svg', 'site.js']:
        shutil.copyfile(SITE / 'assets' / name, OUT / 'assets' / name)
    (OUT / 'assets' / STYLESHEET).write_bytes(CSS)
    for number, key in enumerate(PAGES):
        path = OUT / url(key).lstrip('/')
        if key != '404':
            path /= 'index.html'
        path.parent.mkdir(exist_ok=True)
        path.write_text(render(key, number))
    print(f'Built {len(PAGES)} pages in dist/site')
