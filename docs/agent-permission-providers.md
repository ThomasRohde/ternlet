# Provider permissions in Ternlet

A provider may ask whether it can send a tool call. Ternlet decides separately whether the actual tool can run. The **Tools** panel controls which capabilities are available. [Agent permissions](agent-permissions.md) govern operations within that access. The **Provider mode** section of the model menu, when offered, changes how the external agent works. Ternlet does not change that mode when you trust an application.

A provider approval cannot enable disabled tools, select a website or workspace, authorize shell access through an application grant, or waive a sensitive disclosure review. An external agent can have its own tools, permissions and saved settings. Ternlet controls only the capabilities it supplies.

## Compatibility matrix

Results below distinguish live provider checks on Windows on 20 December 2026 from installed adapter inspection and offline protocol fixtures. The host checks used disposable working directories and synthetic tools. The [desktop verification report](agent-permission-verification.md) covers separate runs with the native application and real Kinetic Studio tools.

| Route and installed version | Identity and provider choices | What happens in Ternlet | Evidence |
| --- | --- | --- | --- |
| [Antigravity ACP](https://antigravity.google/docs/ide/extensions/acp/) 1.5.18+ (1.x; tested on 1.5.18, 1.6.2, 1.6.4) | Programmatic tool name, call ID and raw input (direct `mcp_<server>_<tool>` in 1.5.18; `call_mcp_tool` over HTTP MCP in 1.6.2+). The tested requests offered only Allow and Deny, both once. CLI permission rules can also apply. | A verified private loopback MCP call can proceed to Ternlet for the real decision. Other requests require review unless the user explicitly enables live per-chat Turbo (`--dangerously-skip-permissions`). | Live before and after results below. |
| [GitHub Copilot ACP](https://docs.github.com/en/copilot/reference/copilot-cli-reference/cli-command-reference) 1.0.39 | The installed MCP permission mapper sends a title, kind and arguments. It omits separate server and tool identity. Its “Always allow” can cover different categories for the provider session. | Review once. Ternlet cannot reliably distinguish a narrowly scoped MCP grant from a broader provider action. | Inspected installed adapter. No live permission claim. |
| [Claude Code ACP](https://github.com/agentclientprotocol/claude-agent-acp/blob/main/src/permissions/options/tools.ts) 0.88.0 with its bundled Claude Code 2.1.293 | ACP name, input and Claude metadata. The adapter can offer a one-time choice or a provider settings update. Plan changes can use different option IDs. | One-time provider review when requested. No automatic provider settings updates. The host enables only `WebSearch` and `WebFetch`, ignores the user's own MCP servers and disables bypass mode. Search is pre-approved. Each fetch asks for a one-time provider review. | Live synthetic `studio_describe` and `scene_apply` in separate ACP sessions each reached the test server once with zero ACP questions. The fixture used strict MCP configuration. On 23 December 2026, adapters 0.88.0 and 0.119.2 with Claude Code 2.1.357 on Linux and a synthetic model endpoint asked before every fetch. |
| [Claude Code CLI](https://code.claude.com/docs/en/cli-reference) 2.1.353 | Non-interactive stream JSON. The CLI has its own tool and permission settings. | The existing command supplies only the Ternlet MCP configuration and permits that server for this process. It enables only `WebSearch` and `WebFetch`. A fetch question arrives as a stream JSON control request and shows the same one-time card. Other questions are declined. Ternlet still checks each of its own operations. | Installed flags and offline launcher tests. Claude Code 2.1.357 on Linux with a synthetic model endpoint asked before every fetch. |
| [Codex ACP](https://github.com/agentclientprotocol/codex-acp/blob/main/docs/air-extensions.md) 2.1.1 with Codex CLI 0.178.0 | ACP call ID and metadata. The adapter distinguishes MCP tool approval, ordinary elicitation, commands, file changes and sandbox requests. Available choices vary. | Explicit provider review. A marked MCP tool approval can offer a Codex-session choice. Turn-scoped permission requests have their own labels. Provider policy amendments and external persistent choices are excluded. | Live synthetic `studio_describe` reached the server once with zero ACP questions. Offline tests verify the distinct response IDs. |
| [Codex CLI](https://developers.openai.com/codex/cli/reference/) 0.178.0 | Non-interactive JSON events. The CLI controls its own sandbox. | The existing runner requests read-only sandboxing and no interactive privilege escalation. No ACP card. Ternlet checks calls received on the private endpoint. | Installed version and offline launcher tests. |
| [Gemini CLI ACP](https://geminicli.com/docs/cli/acp-mode/) 0.65.0 | Current documentation describes `_meta["gemini-cli"].mcp` with server and tool names. The installed permission mapper omits this metadata. It has separate tool, server and saved choices. | Review once. A tool-only Gemini session choice is available only with the documented structured Ternlet target and matching option ID. Server-wide and permanently saved choices are excluded. | Installed adapter inspection and protocol fixtures. No live permission claim. |
| [Custom ACP](https://agentclientprotocol.com/protocol/v1/tool-calls) | The executable chooses its options, metadata and modes. Labels and names are untrusted. | Explicit one-time review when available. No Antigravity forwarding, implicit persistence or inferred permission from a matching name. | Local subprocess fixtures including concurrent sessions, cancellation and stale responses. |
| [Native Claude Messages API](https://platform.claude.com/docs/en/agents-and-tools/tool-use/overview) | Structured client tool use with call ID, name and input. | Ternlet receives the operation directly. No separate ACP decision. | Offline streaming fixture. |
| [OpenAI-compatible APIs](https://developers.openai.com/api/docs/guides/function-calling) and local models | Function call ID, name and JSON arguments. Actual model support varies. | Ternlet receives the operation directly. No ACP decision. Tools-off conversations reject unsolicited calls. | Live OpenAI Chat Completions and offline fixtures. Local models were not tested live. |

In native Balanced runs with Antigravity, Codex ACP, Claude Code ACP and OpenAI Chat Completions, a blank Studio project received a red cube after one visible edit review. Claude repeated one failed inspection. Only Antigravity sent provider permission requests for those probes. The API run used `gpt-4.1-mini`. The [attachment compatibility checks](agent-provider-support.md) encountered a Copilot usage limit and a Gemini client compatibility error. They did not verify permission behavior for either provider. Credentials, usage limits, model support and external configuration can change the observed results.

### Provider execution and persistence

The ACP session advertises the modes and choices that the adapter supports. Selecting a mode in the provider menu sends a provider session update. Choices such as a provider plan mode, model or effort setting do not supply a Ternlet capability. For the CLI fallbacks the launch arguments determine the execution policy. The direct APIs return structured calls for Ternlet to execute and have no external process-mode selector.

Ternlet can remember an application or tool rule in the browser profile. It does not write external provider permission files. Codex and Gemini can offer specific provider-session options when the adapter supplies their structured metadata and option IDs. Claude settings updates, Copilot's ambiguous “always” scope and unknown persistent options are excluded. A new ACP connection can end a provider-session approval even within one Ternlet conversation. If a provider offers no understood positive response, the user can decline or cancel.

## How Antigravity forwarding works

The host launches the installed Windows `agy.exe` with `acp --stdio` (and `--dangerously-skip-permissions` only when the user explicitly toggles **Turbo (skip provider prompts)** for that live conversation). The tested adapters emit an in-progress tool call, a pending update and a permission request — either direct `mcp_<server>_<tool>` (`1.5.18`) or `call_mcp_tool` with `ServerName`, `ToolName` and `Arguments` (`1.6.2+`). The host checks the active ACP session and one unused call ID. The programmatic name and structured input must agree across the sequence. A display title, tool summary or look-alike name cannot establish identity.

The host binds a fresh, random server name to the private loopback Ternlet MCP channel (HTTP MCP or stdio bridge) for one connection. This name is visible to the model. It is independent of the private endpoint credential. The host verifies that the tool is currently advertised, checks the tested option IDs and allows only the one-time forwarding response. The application checks the active task and tool availability again. No approval is stored for the eventual MCP call.

The actual MCP request carries its own arguments. At that boundary Ternlet resolves the current destination, registered tool and applicable policy. A different payload has no earlier approval to consume. A cancelled turn clears pending matches. A retired call ID cannot be reused on that connection. A new connection has a different server name and a fresh ledger. No provider response alone causes an operation.

### Claude Code web tools

Ternlet passes an explicit `ask` rule for `WebFetch`. Claude Code applies it before `allow` rules in the user's settings, its list of approved documentation sites and its automatic modes. Without the rule, any of these can fetch a page with no question. YOLO does not answer provider questions, so the card appears there too. Search queries go to Anthropic with no card, including after a chat handles local information. Ask Ternlet sessions get neither tool.

### When a separate provider question remains

Ternlet reads **Approval Wait Time** when each ACP question arrives. At the deadline Ternlet cancels that question and removes its card. A late reply cannot approve it. Choose **Never** to disable Ternlet’s deadline. An adapter may stop waiting earlier.

- An unrecognized adapter version, a custom launcher, a public endpoint, an ambiguous tool or missing call information falls back to review. Supported versions are `1.5.18` and newer `1.x` releases (verified live on `1.5.18`, `1.6.2` and `1.6.4`) at the default Windows installation under `AppData/Local/agy/bin` in the user's home directory; structural frame checks fail closed if a future `1.x` release changes its wire format. The integration does not depend on a particular model.
- [Antigravity permissions](https://antigravity.google/docs/permissions/?tab=cli) support rules such as `mcp(ternlet/studio_describe)`. Denials take priority over review rules, then allowances. To preserve existing rules, the host keeps the original server name and manual path when it finds MCP rules or cannot safely interpret the default settings file. Ternlet only reads the relevant settings and never writes provider preferences.
- **Turbo (skip provider prompts)** in the Antigravity shield menu or model menu is a live, per-conversation override that reconnects `agy acp --stdio --dangerously-skip-permissions`. It is never persisted to settings or saved chats and never enabled by Ask Ternlet or by trusting a website. Ternlet’s own permission shield still checks browser and website tool calls.
- For other ACP agents, a response is bound to the exact question, including when two sessions use identical IDs. Missing or duplicate option identifiers fail closed. An unsupported or ambiguous choice is never replaced with an “always” response. An ACP option labeled “always” can have materially different effects across providers.
- Claude Code ACP 0.88.0 marks `exit-plan-default` as `allow_once`, but selecting it leaves plan mode and sets manual edit approval for the provider session. Ternlet labels this choice **Leave plan mode · manual edits** and omits the automatic and bypass options.
- If the remaining question is about sharing private information, changing a file or a privileged operation, review the destination and proposed action. An application grant cannot remove those safeguards.

## Reproducing the checks

Run the offline host and parallel ACP fixtures with `cargo test --locked -p agent-host`. They include malformed choices, changed arguments, missing metadata, cross-request replies, concurrent calls, expired matches and provider restrictions.

The opt-in probe below uses the installed Antigravity login and can consume account quota. It creates temporary data and working directories. Its three synthetic tools return receipts without reading a website or applying changes to a real scene.

```powershell
cargo run --locked -p agent-host --example permission_probe -- --live
```

| Synthetic studio sequence | ACP questions received | Automatic forwarding decisions | Provider questions requiring manual review | Verified MCP calls |
| --- | ---: | ---: | ---: | ---: |
| Standard server name before integration | 3 | 0 | 3 | 3 |
| New agent host with verified bridge | 3 | 3 | 0 | 3 |

The baseline protocol harness answered each matching request individually. The new host probe required a verified handoff for each of `studio_describe`, `scene_inspect` and `scene_apply`. It rejected any other request. These counts measure the provider boundary. They exclude Ternlet's own application policy and browser approval cards.
