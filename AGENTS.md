# Working on Ternlet

Ternlet is a Windows browser built with Rust, GPUI and the system WebView2 runtime. Use a disposable profile for UI tests. Preserve the user's data and unrelated changes. Follow [CONTRIBUTING.md](CONTRIBUTING.md) and run `cargo test --workspace --locked` on Windows before delivery.

## Keep built-in Help current in every change

A user-facing change includes its documentation in the **same change**. This applies when adding, changing, moving, renaming or removing a feature, even for small fixes. Check control names and locations, defaults, shortcuts, settings, provider support, file formats, permissions, privacy, approvals, errors, troubleshooting and visual workflows.

1. Run `node scripts/help.mjs impact` and inspect the actual diff. Use `--base REF` to review a specific range. Treat the results as prompts. Also review affected guides the path map missed.
2. Update or create `help/articles/<id>.md`. Keep IDs stable. Update links, related guides, keywords, `help/index.json`, `help/features.json`, contextual destinations and `help/actions.json` as needed. Remove obsolete instructions. Edit source definitions for generated references in `crates/ternlet-help/reference.rs` and the application.
3. Check steps and examples in the running app. Review screenshots and illustrations in `help/assets/` and replace outdated ones using safe demo data. Verify contextual links and the actual search terms a reader will use.
4. Run `node scripts/help.mjs check` with Node 24 or newer. Resolve failures. If behavior is unchanged, record exactly why in the completion report and, for each flagged feature without a Help edit, in a Git commit trailer, e.g. `Help-reviewed: permissions - Renamed a private helper. Prompts and defaults are unchanged.` Preserve trailers when squashing.
5. Report the articles and assets changed, verification performed and anything unverified. If there is no user-facing Help impact, explain why explicitly.

Before a release, update `help/articles/whats-new.md` and `CHANGELOG.md`, run `node scripts/help.mjs audit --version X.Y.Z` and verify the packaged binary. See [Help maintenance](docs/help-maintenance.md) for authoring, review evidence, generated references, CI and release commands.
