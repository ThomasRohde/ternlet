# Maintaining Ternlet Help

Help ships inside Ternlet. The browser, local search and agent tools consume one catalog built from [help/articles](../help/articles/). Update it in the same change as the product. The [repository checklist](../AGENTS.md) applies to every contributor and agent.

## Review a change

Run from the checkout root with Node.js 24+, Git and the workspace Rust toolchain. These scripts need no npm install.

```powershell
node scripts/help.mjs impact
node scripts/help.mjs check
```

`impact` lists the affected feature IDs, code paths, contextual destinations, guides and images. It reports outstanding reviews without failing on them. `check` enforces coverage, checks the static UI and runs `cargo test -p ternlet-help --locked`. The Rust build and tests validate the navigation and article set, metadata, links and anchors, assets, actions, generated references, search and bundled catalog.

By default the comparison starts at the merge base of HEAD and `origin/main`, falling back to HEAD when the remote reference is absent. It includes committed changes, staged and unstaged work, untracked files and both sides of moves. For an explicit comparison use the same base with both commands.

```powershell
node scripts/help.mjs impact --base v1.23.2
node scripts/help.mjs check --base v1.23.2
```

Review every flagged article in context. Try the steps in Ternlet with a disposable profile. Check discoverability, terminology, screenshots, related guides, keyboard access and privacy implications. Search for the old and new names. Include other affected guides even if the script misses them.

If the product behavior is unchanged, record exactly why in a Git commit message. Use one line per uncovered feature, using IDs from `impact`. For example, a permissions-only refactor can include this trailer.

```text
Help-reviewed: permissions - Moved the existing prompt formatter into a helper. Wording and approval behavior are unchanged.
```

Put the trailer at the end of the commit message, separated from the body by a blank line. It can accompany the relevant code or a later commit in the comparison. Preserve it when squashing. A later source change in that area invalidates it. For a local check before committing, supply the reason temporarily.

```powershell
node scripts/help.mjs check --review "permissions - Moved the existing formatter. Prompts are unchanged."
```

`--review` is repeatable and has no persistent effect. CI and release audits require the commit evidence. Always explain the result in the PR and completion report. If the behavior did change, update the handbook.

## Write a guide

1. Choose a stable lowercase ID, such as `agents/permissions`. The file `help/articles/agents/permissions.md` becomes `ternlet://help/agents/permissions`. Preserve published addresses and check existing bookmarks before changing IDs.
2. Put one JSON object on the first line. Follow it with a blank line and the article body. Keep the title, summary, keywords and related IDs useful for a reader. Include common language, synonyms and former feature names in keywords.
3. Add the ID to one section of [help/index.json](../help/index.json) and to the relevant feature in [help/features.json](../help/features.json). If removing a guide, retire references in the same change.
4. Use short task headings, actual control names, steps, examples and the result a reader should expect. State exactly what the browser shares or changes. Test every instruction on the shipping interface.
5. For a screenshot, use demonstration data, capture the real application and add the image to `help/assets/`. Describe what matters in its alternative text. Review affected captures even if the textual steps still work.

A small source example follows.

```markdown
{"title":"Choose an agent","summary":"Set up an agent for this tab.","keywords":["provider","connect"],"related":["agents/providers","agents/permissions"]}

## Choose a provider

Press `Ctrl+I` and choose an agent. Read [Provider options](agents/providers) before sharing information.

[Open settings](action:settings)
```

Link to other guides by ID and to headings by ID plus `#heading-slug`. Use level-two headings for anchors. An image reference looks like `![The approval menu beside Send](assets/approval-menu.png)`. Use fenced `prompt` blocks for copyable prompts.

Internal addresses come from the [canonical address constants](../crates/ternlet-help/src/addresses.rs) shared by the browser and the reference generator.

Keep an action in [help/actions.json](../help/actions.json) and implement its handler in the native browser before linking to it. Test that the action runs only on explicit user input. For F1 or a Learn more link, review the destination in [the native Help integration](../crates/app/src/browser/help.rs) and add a routing test.

Use root-relative URLs for shell assets in `help/ui/`. Keep scripts, styles, illustrations and fonts local. The shell check scans literal HTML and CSS references and literal resource paths in JavaScript. The native check compares the action registry with the dispatch table and checks literal destinations in `open_help`, `help_context`, `settings_page`, `permission_guide` and built-in Canvas. When moving the dispatch table or adding a routing function, update `checkNativeRoutes` in `scripts/help-impact.mjs` and its fixtures. Exercise dynamic routes, generated URLs and every interaction offline in a running build.

The [Windows Help journeys](../tests/help/README.md) cover the real address bar, screenshots, command palette, bookmarks, provider isolation and restart. Use the same tests to refresh images and generate an inventory from the packaged catalog.

## Maintain the map and references

Each entry in `help/features.json` has a feature ID, one or more `paths` globs or `browser` function names, a default `context` guide and a set of relevant `articles`. Use repository-relative paths with forward slashes. The image list comes from the articles. Keep mappings specific enough to distinguish unrelated workflows.

- For the large `crates/app/src/browser.rs` module, the script reads changed functions from both sides of each diff. A new or unregistered method and a change to a declaration also trigger the file-wide review, even alongside a mapped shortcut or command.
- Both the old and new maps are checked so that deleting a feature and its mapping still calls for a review. When moving a feature to a different guide, update the current mapping. Changes to a previously associated guide alone do not cover the new workflow. Register new product paths when `unmapped` appears.
- Review changes to Ask Ternlet's provider, tools and data handling under `ask-ternlet`. Check the getting-started disclosure, agent prompts, troubleshooting and privacy guidance.
- Each flagged feature requires an edit to one of its mapped guides or images, or its own review reason. An unrelated article outside that set does not satisfy the check.
- A diff can show that a guide changed. Only a reviewer can determine whether all affected instructions, examples and images remain accurate.

[reference.rs](../crates/ternlet-help/reference.rs) builds shortcut and file-format reference sections from `bind_browser_keys` in [browser.rs](../crates/app/src/browser.rs) and `EXTENSIONS` in [local_file.rs](../crates/webview-host/src/local_file.rs). Update action descriptions and check prose examples when changing bindings. Review the built-in address list alongside new internal destinations. Test the browser and generated reference together.

[Help CI](../.github/workflows/help.yml) checks the merged PR against its base SHA and a push to main against the prior SHA. It runs on Canvas-only changes too. Run the disposable Git fixtures and local provider tests independently with the following command.

```powershell
node --test tests/help/maintenance.test.mjs tests/help/ask-provider.test.mjs
```

These fixtures exercise unrelated documentation edits, shortcut changes, feature addition and removal, renames, Canvas-only changes, scoped reviews, invalid links and release evidence. CI and the release audit also run them automatically.

## Audit a release

Fetch tags and full history. Review every user-visible change since the preceding release. Include fixes, changed defaults and deleted workflows. Verify affected guides, screenshots and examples using a safe test profile. Add an exact version heading such as `## 1.24.0` to [What’s new](../help/articles/whats-new.md) with user-facing details and guide links. Update [CHANGELOG.md](../CHANGELOG.md) using the existing release format.

```powershell
$version = "1.24.0" # Replace with the proposed workspace version
node scripts/help.mjs audit --version $version
if ($LASTEXITCODE -ne 0) { throw "Help audit failed" }
.\installer\build-installer.ps1 -Version $version
$check = Start-Process -FilePath .\dist\ternlet.exe -ArgumentList '--verify-help',$version -WindowStyle Hidden -Wait -PassThru
if ($check.ExitCode -ne 0) { throw "Packaged Help verification failed" }
```

The audit compares with the highest earlier stable `vX.Y.Z` tag reachable from HEAD. Use `--base REF` to select a different comparison explicitly. It enforces feature reviews, matching release and workspace versions, a changed What’s new article with the requested heading and a versioned changelog entry. [Release CI](../.github/workflows/release.yml) blocks packaging on failed validation and verifies the embedded resources and version of the shipped executable before upload. A manual rebuild of a historical tag predating Help has no handbook to verify.

Finally, open the standalone executable away from the source checkout. Without internet access, open `ternlet://help`, search for a changed feature, follow a contextual link, check its screenshot and confirm the displayed version. Report any verification that required a provider or was unavailable.
