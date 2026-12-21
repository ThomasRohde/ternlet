# Contributing to `Ternlet`

Thank you for your interest in contributing to `Ternlet`!

## Prerequisites (Windows)

- **Rust toolchain** (edition 2024, `rustc` 1.88+ via `rustup`)
- **Microsoft Edge WebView2 Evergreen Runtime** (pre-installed on Windows 11 and modern Windows 10)
- **Windows 10/11 SDK** (`rc.exe` for embedding the Windows application icon via `winresource`)
- **Node.js 24+** for built-in Help validation and JavaScript tests
- **Inno Setup 6** (optional — only needed to build the Windows `.exe` installer locally)

## Workspace Architecture

| Crate | Purpose |
|---|---|
| `crates/webmcp-protocol` | Shared WebMCP tool descriptors, JSON bridge messages, and protocol trace types |
| `crates/webmcp-bridge-js` | Injected JavaScript WebMCP runtime (imperative + declarative `<form>` + legacy compat) and bundled Playground HTML |
| `crates/webview-host` | Direct Windows Edge WebView2 COM host (`webview2-com`), CDP bridge, shortcut forwarding, DWM/theme sync |
| `crates/mcp-hub` | Local `rmcp` Streamable HTTP MCP server + `--mcp-stdio-bridge` adapter with multi-tab exposure policies |
| `crates/agent-host` | Embedded ACP (`agent-client-protocol`), Claude/Codex CLI, and Direct OpenAI-compatible LLM tool loop |
| `crates/app` | GPUI + `gpui-kit` 1.0 native desktop UI, Command Palette, Tools Inspector, Agent Chat, Settings, and Conformance Reports |
| `crates/ternlet-help` | Embedded Help catalog, search, agent reference data and handbook validation |

## Development Workflow

```powershell
# Run unit tests across all workspace crates
cargo test --workspace

# Run the browser locally
cargo run --bin ternlet

# Build the release executable and lightweight Windows installer
.\installer\build-installer.ps1
```

## Built-in Help

Include Help changes in the same PR as any change to user-facing behavior. Run `node scripts/help.mjs impact` to find related guides, screenshots and contextual links. Verify the actual user steps, then run `node scripts/help.mjs check`. If a flagged change leaves the user experience unchanged, record a specific `Help-reviewed: feature-id - reason` Git commit trailer. Retain the trailer in the final commit if squashing.

See [AGENTS.md](AGENTS.md) for the checklist and [Help maintenance](docs/help-maintenance.md) for authoring, CI evidence and the release audit.

## Guidelines

- **Windows WebView2 Z-Order:** WebView2 renders as a native Win32 child `HWND` above GPUI's DirectX surface. Any full-window overlay (such as the `Ctrl+K` Command Palette) must hide the viewport via `WebViewHost::set_viewport_visible(false)` while open and restore it on close. Right-dock popups stay inside the GPUI dock with no HWND overlap.
- **No Bundled Chromium:** Always reuse the system Evergreen WebView2 Runtime (`PCWSTR::null()`).
- **Keep Zero Warnings:** Ensure `cargo test --workspace` compiles cleanly without compiler warnings before opening a PR.
