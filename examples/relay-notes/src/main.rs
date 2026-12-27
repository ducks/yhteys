use anyhow::{Context, Result, ensure};
use pulldown_cmark::{Event, Parser, Tag, html};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fs, path::Path};
use yhteys::{Payload, Resource, token};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Blog {
    id: String,
    name: String,
    tagline: String,
    sequence: u64,
    budget: u64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Front {
    id: String,
    title: String,
    published: String,
    summary: String,
    #[serde(default)]
    draft: bool,
}
#[derive(Serialize)]
struct Post {
    path: String,
    payload: Payload,
    #[serde(skip)]
    body: String,
}
#[derive(Serialize)]
struct Publication<'a> {
    id: &'a str,
    name: &'a str,
    sequence: u64,
    budget: u64,
    source: &'a str,
    resources: &'a [Post],
}
#[derive(Serialize)]
struct Target {
    name: &'static str,
}
#[derive(Serialize)]
struct Config<'a> {
    version: u8,
    targets: [Target; 1],
    publication: Publication<'a>,
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
fn parse(src: &str) -> Result<Option<Post>> {
    let (meta, md) = src
        .strip_prefix("+++\n")
        .and_then(|s| s.split_once("\n+++\n"))
        .context("expected +++ TOML front matter")?;
    let f: Front = toml::from_str(meta)?;
    if f.draft {
        return Ok(None);
    }
    ensure!(
        f.id.starts_with("p_") && token(&f.id),
        "use a stable p_ identifier"
    );
    ensure!(
        !md.trim().is_empty() && !f.summary.trim().is_empty(),
        "empty body or summary"
    );
    let payload = Payload {
        id: Resource(f.id),
        kind: "article".into(),
        title: f.title,
        abstract_text: f.summary,
        published_at: f.published,
        related_to: vec![],
    };
    payload.validate()?;
    Ok(Some(Post {
        path: format!("{}.html", payload.id.0),
        payload,
        body: md.into(),
    }))
}
fn markdown(src: &str, paths: &BTreeSet<&str>) -> Result<String> {
    for event in Parser::new(src) {
        match event {
            Event::Html(_) | Event::InlineHtml(_) | Event::Start(Tag::Image { .. }) => {
                anyhow::bail!("raw HTML and embedded images are disabled")
            }
            Event::Start(Tag::Link { dest_url, .. }) => {
                ensure!(paths.contains(dest_url.as_ref()), "unknown page {dest_url}")
            }
            _ => {}
        }
    }
    let mut out = String::new();
    html::push_html(&mut out, Parser::new(src));
    Ok(out)
}
fn date(p: &Post) -> &str {
    &p.payload.published_at[..10]
}
fn page(blog: &Blog, title: &str, content: &str) -> String {
    let name = esc(&blog.name);
    let title = esc(title);
    format!(
        r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title} · {name}</title><link rel="stylesheet" href="theme.css"></head>
<body><header><a class="brand" href="index.html"><i aria-hidden="true"></i>{name}</a>
<nav><a href="index.html">Journal</a><a href="archive.html">Archive</a></nav></header>
<main>{content}</main><footer><span>{name}</span><span>Built with Yhteys</span></footer></body></html>"#
    )
}
fn listing(p: &Post, summary: bool) -> String {
    let desc = if summary {
        format!("<span>{}</span>", esc(&p.payload.abstract_text))
    } else {
        String::new()
    };
    format!(
        r#"<a class="row" href="{}"><time>{}</time><div><strong>{}</strong>{desc}</div><b aria-hidden="true">↗</b></a>"#,
        p.path,
        date(p),
        esc(&p.payload.title)
    )
}
fn render(dir: &Path, blog: &Blog, posts: &[Post]) -> Result<()> {
    let paths = posts
        .iter()
        .map(|p| p.path.as_str())
        .chain(["index.html", "archive.html"])
        .collect::<BTreeSet<_>>();
    ensure!(paths.len() == posts.len() + 2, "duplicate post ID");
    let mut home = format!(
        r#"<section class="hero"><div><small>Freenet journal</small><h1>{}</h1><p>{}</p></div>
<div class="figure" aria-hidden="true"><div class="orbit"></div></div></section>
<div class="label"><small>Latest entries</small><a href="archive.html">View archive →</a></div>"#,
        esc(&blog.name),
        esc(&blog.tagline)
    );
    let mut archive = String::from("<h1>Archive</h1>");
    let mut year = "";
    for (i, p) in posts.iter().enumerate() {
        if i < 5 {
            home.push_str(&listing(p, true));
        }
        if year != &date(p)[..4] {
            year = &date(p)[..4];
            archive.push_str(&format!("<h2>{year}</h2>"));
        }
        archive.push_str(&listing(p, false));
        let mut article = format!(
            r#"<article><time>{}</time><h1>{}</h1>{}"#,
            date(p),
            esc(&p.payload.title),
            markdown(&p.body, &paths)?
        );
        if let Some(prev) = posts.get(i + 1) {
            article.push_str(&format!(
                r#"<a class="previous" href="{}">Earlier · {} →</a>"#,
                prev.path,
                esc(&prev.payload.title)
            ));
        }
        article.push_str("</article>");
        fs::write(dir.join(&p.path), page(blog, &p.payload.title, &article))?;
    }
    fs::write(dir.join("index.html"), page(blog, "Journal", &home))?;
    fs::write(dir.join("archive.html"), page(blog, "Archive", &archive))?;
    fs::copy("theme.css", dir.join("theme.css"))?;
    Ok(())
}
fn main() -> Result<()> {
    let b: Blog = toml::from_str(&fs::read_to_string("blog.toml")?)?;
    ensure!(
        token(&b.id) && !b.name.trim().is_empty() && b.sequence > 0,
        "invalid publication"
    );
    let mut posts = vec![];
    for file in fs::read_dir("posts")? {
        let file = file?;
        let path = file.path();
        if path.extension().is_some_and(|x| x == "md") {
            ensure!(
                file.file_type()?.is_file(),
                "expected a regular Markdown file"
            );
            if let Some(p) = parse(&fs::read_to_string(&path)?.replace("\r\n", "\n"))
                .with_context(|| path.display().to_string())?
            {
                posts.push(p)
            }
        }
    }
    ensure!(!posts.is_empty(), "no published entries");
    posts.sort_by(|a, b| {
        b.payload
            .published_at
            .cmp(&a.payload.published_at)
            .then(a.path.cmp(&b.path))
    });
    let cfg = Config {
        version: 0,
        targets: [Target { name: "preview" }],
        publication: Publication {
            id: &b.id,
            name: &b.name,
            sequence: b.sequence,
            budget: b.budget,
            source: "site",
            resources: &posts,
        },
    };
    let config = toml::to_string_pretty(&cfg)?;
    fs::create_dir_all("build")?;
    let temp = tempfile::tempdir_in("build")?;
    render(temp.path(), &b, &posts)?;
    if Path::new("build/site").try_exists()? {
        let old = tempfile::tempdir_in("build")?;
        fs::rename("build/site", old.path().join("site"))?;
    }
    fs::rename(temp.path(), "build/site")?;
    fs::write("build/yhteys.toml", config)?;
    println!("{} posts · build/site/index.html", posts.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drafts_are_private() {
        let source = "+++\nid='p_ab'\ntitle=''\nsummary=''\npublished='2026-12-27T12:00:00Z'\ndraft=true\n+++\n";
        assert!(parse(source).unwrap().is_none());
        assert!(parse(&source.replace("true", "false")).is_err());
    }

    #[test]
    fn only_internal_links() {
        let paths = BTreeSet::from(["index.html"]);
        assert!(
            markdown("[Home](index.html)", &paths)
                .unwrap()
                .contains("href=\"index.html\"")
        );
        for body in [
            "<script>alert(1)</script>",
            "[bad](javascript:alert)",
            "[bad](../foo)",
            "![bad](image.png)",
            "[private](draft.html)",
        ] {
            assert!(markdown(body, &paths).is_err());
        }
    }
}
