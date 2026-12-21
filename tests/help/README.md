# Test the installed handbook

Run from the root of a Windows checkout with the Rust toolchain, WebView2, Node.js 24+, Python 3.11+, pywin32, psutil, Pillow and websockets 15+. The Windows journeys copy the requested executable into a disposable profile under `reports/help`. They restrict page inspection to the spawned test browser and loopback fixtures, use sample data and never type into the foreground application.

## Build and exercise Help

```powershell
node scripts/help.mjs check
cargo build --release --locked --bin ternlet
python -B tests/help/entries.py --build release
python -B tests/help/contexts.py --build release
python -B tests/help/actions.py --build release
python -B tests/help/reading.py --build release --all
python -B tests/help/native.py --build release --dark
python -B tests/chrome/native.py --agent --bar 11
```

- `entries.py` opens Help from New Tab, the toolbar, a command palette result and Page tools with F1. It saves a guide, reopens a different guide from Favorites and restarts the isolated application.
- `contexts.py` presses F1 in Canvas, provider settings, the Access, Rules and Activity pages, the extension manager and a disposable local text file. It checks that an InPrivate Help tab remains searchable with Ask disabled and stays out of session restore.
- `actions.py` exercises all eight guide actions with real clicks, checks each destination and verifies that script-generated clicks leave the active tab unchanged.
- `reading.py` uses the address bar, keyboard search, deep links, wide and narrow layouts, inline screenshots, a missing article and the Topics button. It verifies the text passed to copy commands using a page-local clipboard substitute. `--all` opens every article from the built-in navigation and writes `inventory.json` with the rendered titles, sections, actions, prompts and images.
- `native.py` launches a [local model fixture](ask-provider.md) and checks that browsing Help and opening Ask send nothing. It tests success with the two read-only tools, cancellation, failure, retry, Back and Forward, a round trip through Canvas and session restoration. Omit `--dark` for the light theme.
- The Chrome agent test opens and closes Help during an active turn. The original task must keep the same working page, conversation and attachment.

To inspect a debug build, omit `--build release` and pass `--exe target/debug/ternlet.exe` to the Chrome test. The tests use Windows messages in logical pixels and verify the target PID. Run them sequentially on an interactive desktop. A new layout can move click targets. Inspect the saved images before adjusting coordinates, and keep the behavioral assertions.

## Refresh the illustrations

The entries journey captures a 1400 × 835 logical client area. Review `welcome.png`, `shield.png`, `canvas-wide.png`, `favorites.png`, `palette.png` and `tools.png` in the printed run directory. The contexts journey also captures `extensions.png` with the manager open on Canvas. Copy approved replacements into `help/assets` using the same filenames. The guide focuses on the menu in the shield and palette thumbnails, then shows the entire window when expanded. Inspect both sizes and update alternative text as needed.

Rebuild, rerun the reading journey and review the new captures. Keep profiles, logs and executable copies out of Git. The [maintenance guide](../../docs/help-maintenance.md) covers feature mapping, CI and release verification.
