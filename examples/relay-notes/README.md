# Relay Notes

A small native Rust blog experiment for Yhteys. Write one Markdown file
per post. The builder creates the HTML and a matching publication config
using the bundled Yhteys crate. The Yhteys CLI signs, stages and syncs.
No separate site generator is needed.

## Try it

From examples/relay-notes with Rust 1.99+, Python 3.11+ and Make, run

    make build
    make preview

Open http://127.0.0.1:8088/ or open build/site/index.html directly.
The loopback preview serves a snapshot. Stop with Ctrl-C and restart after
editing. Set PORT=8089 on the Make command to change ports. The preview
adds a local RSS 2.0 feed at /feed.xml in a temporary copy. The feed has
loopback links and is excluded from Freenet. Current Yhteys staging
doesn't accept XML.

## Write

    make new-post

Edit the new file under posts/. Fill in title, summary and the body, then
set draft to false. Keep the generated ID permanently. The filename can
change. Published dates are UTC with whole seconds. Link to another entry
as in `[an earlier post](p_8d5703.html)` inside your Markdown. Only explicit
page filenames in this build work. Raw HTML, images and external links
are disabled in this experiment.

Edit blog.toml for the journal name, tagline and publishing limits.
Edit theme.css for colors and layout. The home page shows the latest five
posts and archive.html includes every published entry. All pages live
beside their assets so links work under the gateway prefix and from disk.

    make check
    make publish-plan

The plan generates a private local test identity under build/.yhteys/
on first use and signs a local staging tree. Keep that directory private.
Never serve the whole build directory. Advance sequence in blog.toml before
signing a changed release. The publication ID and post IDs should stay
fixed. Yhteys v0 signs metadata. A body-only edit leaves the resource
revision unchanged. Edit the summary when the meaning changes.

## Test through real Freenet nodes

    make demo

This requires Linux user and network namespaces, Nix, and Berth. The
default BERTH is ../../../berth/target/release/berth. Override it with an
executable path if needed. The demo uses the bundled Yhteys flake for
Freenet and fdev. It makes a disposable three-peer Berth project, creates
fresh website and publication keys, publishes through node-1 and checks
the signed manifest and every staged file through node-3. After shutdown
it rebuilds the reading list in an offline namespace and checks all post
payloads and revisions against the signed release. The last successful
reader output remains in build/journal.json until the next demo.

This test has no persistent contract. Its keys and the private peer lab
are discarded, and each run gets a different address. No public deployment
command is configured. The preview signing key is independent of the demo.

## What the experiment tests

The author writes post metadata once. The Rust builder validates it with
Yhteys, and a second reader can index it without knowing anything about the
theme. The main open decisions are how to represent body changes in the
signed payload and how to provide portable feed links to node-only readers.

## Test publisher failure

Run `make resilience` to publish a temporary copy, kill the publishing
node and verify both the original and an update from readers that join
after the respective crashes. The test also restarts the only remaining
peer from its own storage. Run `make resilience-continuous` to keep that
peer running through both releases. In this private test the joining
nodes use Freenet's gateway role to accept inbound connections after
the crashes. See RESILIENCE.md for controls, checksums and limits.
