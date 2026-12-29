# Yhteys website

Use Python 3.11+ and Make from the repository root.

    make site-build
    make site-preview

Open http://127.0.0.1:8175/ and stop with Ctrl+C. Use SITE_PORT=8180
to change the port. The site-dev alias also builds before serving.
Rebuild after edits. The generated directory dist/site is replaced on
each build. The rest of dist stays untouched.

The output expects a domain root. Each directory contains its own index.html.
The preview returns the contents of 404.html with HTTP 404 on missing paths.
Configure the same error document and status on any future static host.
The website uses scripts and a webfont, so it is separate from the restricted
v0 publisher export used in the demos. It needs no running Yhteys service.

## Routes and editing

- / uses pages/home.html for the cover and editable overview illustration.
- /how-it-works/ traces one object through two mirrors.
- /getting-started/ runs the local proof.
- /guides/ lists tasks from GUIDES in build.py.
- /publishers/ includes the checked-in examples/art/yhteys.toml.
- /aggregators/ covers collection output and recovery.
- /protocol/ embeds the signed public specs/v0/examples/art.json fixture.
- /examples/ walks through Relay Notes.
- /404.html provides Home and Guides links.

Add a guide by creating site/pages/slug.html with the article body. Register
the slug, heading, description and next slug in PAGES in site/build.py. Add
it to GUIDES and the route list in site/verify.cjs. The shared template
supplies the masthead, H1, folio, canonical URL, active links and footer.
Use absolute directory links with a trailing slash. Escape literal code
and wrap it in <pre tabindex="0"><code>…</code></pre>. The script adds
copy controls. Keep BASE and REPO in build.py aligned with the project.

## Assets

The two WebP plates, PNG paper tiles, SVG mark and Inter Tight variable
font are the supplied Yhteys-Starter.zip assets. The plates are unchanged
at 1536 × 748. The CSS, theme script and overview drawing adapt the starter
proof. Font source https://github.com/google/fonts/tree/main/ofl/intertight
under SIL OFL 1.1, bundled in assets/OFL.txt. Reference PNGs, test captures,
development tools and the proof are excluded from dist/site.

## Checks and review

With Node 24 and npm, install the locked browser test dependency and
Chromium once, then run the checks from the repository root.

    npm ci --prefix site
    site/node_modules/.bin/playwright install chromium
    make site-test

The test serves dist/site on a temporary loopback port, checks paths and
assets, page metadata, keyboard and history navigation, reload, theme
persistence, denied storage, script-free reading, clipboard feedback and
missing pages. It saves both modes at 1536×1024, 1440×900, 1024×768,
768×1024, 390×844 and 320×640 in dist/site-proofs. Inspect the full-page
phone captures for the mast, disc, foreground pole, cabins and wires.

For a full-size comparison set REFERENCE to the extracted starter's
reference directory and use ImageMagick from the repository root.

    for mode in day night; do
      magick "$REFERENCE/$mode.png" "dist/site-proofs/$mode-1536.png" \
        -define compose:args=50 -compose blend -composite "dist/site-proofs/$mode-overlay.png"
    done

In Chromium at 1536px the heading starts near y=151 and ends at a baseline
near y=530. The four right edges fall near x=652, 546, 567 and 530.
The primary action starts near y=719 and the overview rule near y=840.
Inter Tight differs in the counters and descenders, especially the g. The
orange capitals are a few pixels shorter than the reference. The type and
line art are solid ink over textured paper. Check at 200% browser zoom
as well. At 1536×1024 the 768 CSS pixel layout should stack with no page
overflow. Long commands scroll inside their own blocks.
