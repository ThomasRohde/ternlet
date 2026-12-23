# Agent providers and file input

For approval choices, verified Antigravity forwarding and provider execution modes, see the [provider permission matrix](agent-permission-providers.md). The attachment checks below cover a different feature.

## What reaches the model

An attachment is a snapshot. The host sends a display name and the relevant content. A tool-enabled conversation can also use an opaque reference to request more sections or inspect the original snapshot. A workspace grant, live document share or generated artifact is a separate capability.

- Document attachments use Ternlet's local extraction. No adapter assumes that a model accepts Office files, PDF uploads or arbitrary file URLs. A provider with tools disabled can work with the extracted text included in the prompt.
- Image input carries the actual PNG, JPEG or WebP bytes. Each image can be at most 8 MiB and a prompt can carry up to 16 MiB of images. The composer applies its own attachment count and storage limits. The selected provider can impose smaller limits.
- Browser context, user text, attached data, local documents and generated files are separate message parts. The host labels browser and attachment content as untrusted. These labels help the model interpret content. Permission checks still happen in Ternlet when a tool runs.
- The host validates image support before sending. If the selected model cannot take images, switch to a vision model, remove the image or paste a text description. Direct API and local models have separate controls for images and tools. Enable image input only for a model and endpoint known to accept it. Turn off tools for a chat-only endpoint.

## Windows verification

The following results are from a test of the Ternlet agent host on 20 December 2026. Each live image test used a new session, a disposable working directory, no Ternlet tools and a synthetic PNG named `capture.png`. The prompt asked for two colored shapes from left to right. A pass required a red circle followed by a blue square or rectangle, with no tool call. This checks visual input through the listed route. Clipboard handling, file permissions and actual tool use are separate checks.

| Route | Tested version or model | Image input and result |
| --- | --- | --- |
| OpenAI Codex with ACP | `codex-acp` 2.1.1 and Codex CLI 0.178.0 | Live pass with negotiated ACP image blocks |
| OpenAI Codex CLI | 0.178.0 | Live pass with `exec --image` |
| Claude Code with ACP | `claude-agent-acp` 0.88.0 and its bundled Claude Code 2.1.293 | Live pass with negotiated ACP image blocks |
| Claude Code CLI | 2.1.353 | Live pass with stream JSON image blocks |
| Antigravity | `agy` 1.5.18 | Live pass over ACP with the stdio MCP bridge configured |
| GitHub Copilot CLI | 1.0.39 | Advertised image support. The default model request failed. The session confirmed a switch to `gpt-5.3-codex`, then reported a usage limit. Image interpretation is unverified. |
| Gemini CLI | 0.65.0 | Session startup reported that this client was no longer supported for Gemini Code Assist for individuals. No image was sent. |
| OpenAI direct | `gpt-4.1-mini` | Live pass using Chat Completions image data URLs |
| Native Claude Messages API | Local streaming HTTP fixture | Simulated user images, tool images and tools off. No live API check. |
| Other OpenAI-compatible and local endpoints | Local Chat Completions HTTP fixture | Simulated user images, tool images and tools off. Actual model support depends on the endpoint. |
| Custom ACP | Local subprocess fixture | Verified image negotiation and delivery, including rejection when the adapter omits support. No third-party custom agent was tested live. |

The native Windows panel also used **OpenAI Direct API with gpt-4.1-mini** for [end-to-end checks](../tests/agent-files/README.md). It interpreted a pasted Windows bitmap, compared PDF and XLSX contents, combined a web tab with an attachment, read browser and shared-preview screenshots, and created and edited an HTML artifact. The other live rows cover the synthetic image through the agent host. No live result for those routes establishes the complete editing workflow.

A provider can support the transport but still refuse a request because of the selected model, account access, usage limits or media size. A successful image prompt also says nothing about whether that adapter passes MCP image results to its model.

## Why the transports differ

**ACP.** Ternlet reads the adapter's [initialization capabilities](https://agentclientprotocol.com/protocol/v1/initialization) and requires `promptCapabilities.image`. It sends [ACP image content blocks](https://agentclientprotocol.com/protocol/v1/content) with base64 data and MIME type. This is a connection-level signal. A model change behind the adapter can still change which requests succeed.

**Codex CLI.** The selected model's [catalog entry](https://learn.chatgpt.com/docs/app-server) supplies `inputModalities`. Older listed entries that omit that field use the documented text and image default. A missing catalog, missing model or malformed modalities leave images disabled. The CLI's [image flag](https://developers.openai.com/codex/cli/reference/) takes a filename. Ternlet creates a new, randomly named temporary file per image and passes only those staging names to the local executable. Windows uses [delete on close](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilew), so the files disappear after the last handle closes, including on failure or cancellation.

**Claude Code CLI.** [Stream JSON input](https://code.claude.com/docs/en/cli-reference) sends text and base64 image blocks over standard input. The Ternlet launcher enables only web search and reviewed web fetch from Claude Code's built-in tools.

**Direct API.** For common model families at recognized official endpoints, Ternlet supplies a starting image setting. An arbitrary compatible server starts with image input disabled, even if the configured model name is familiar. Tool calling defaults on to preserve existing Direct API profiles. The settings are independent. With tools off, the host omits the schema and rejects unsolicited calls. Text-only requests still use plain string content.

- The native Claude adapter sends [base64 image blocks](https://platform.claude.com/docs/en/build-with-claude/vision) and nests returned images in the matching [tool result](https://platform.claude.com/docs/en/agents-and-tools/tool-use/handle-tool-calls).
- Chat Completions uses [image data URLs](https://developers.openai.com/api/docs/guides/images-vision). Its [tool messages](https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create) take text. After answering all tool call IDs, the host adds one user-role message containing the returned images, labeled with their originating tool and call ID as untrusted results.
- Screenshots and image inspection can return actual pixels through the private MCP channel. The direct host applies a separate 16 MiB image budget to tool results within a turn. When an image is unavailable to the model, the host keeps the text result, includes a reason with the result and warns the user. An external ACP or CLI agent decides how it handles MCP image results.

## History and privacy

Direct API requests can repeat the active prompt and tool results during the steps of a single turn. At the end of a successful turn, Ternlet retains up to eight pairs of user and assistant text in the direct session, shortening each to about 8 KiB. Raw attachment blocks, browser context, hidden reasoning, tool arguments and tool results are omitted from this history. A user or model can still quote sensitive content in ordinary text. Failed and cancelled direct turns are dropped from the request history.

Raw attachment message types have no chat serializer or debug formatter. Sensitive request errors use local explanations to avoid displaying provider responses that echo file contents or names. A failed send can already have reached the provider. Retrying sends the prompt again. Revocation prevents future Ternlet access and cannot retract data already delivered.

External executables can maintain their own transcripts, caches, tools and permissions. Ternlet's grants govern the tools it supplies. They do not sandbox a separately installed agent or override the provider's data retention policy. Use only a provider you trust with the attached data.

## Reproducing the checks

Run the offline host tests with `cargo test --locked -p agent-host`. These include local protocol fixtures. The live image test is ignored by default. It uses the chosen provider's existing authentication and can consume quota.

In a temporary PowerShell session, list a provider's available model IDs and verify the handshake without sending a prompt.

```powershell
$env:TERNLET_VISION_PROVIDER = 'copilot'
$env:TERNLET_VISION_LIST_ONLY = '1'
cargo test --locked -p agent-host live_vision -- --ignored --nocapture --test-threads=1
```

For a live image check, set `TERNLET_VISION_LIST_ONLY` to `0`. Optionally set `TERNLET_VISION_MODEL` to an ID from the current catalog. The test waits for the current session to confirm the selection and does not save Ternlet preferences. Run the same Cargo command again.

Supported test selectors are `codex-acp`, `codex-cli`, `claude-acp`, `claude-cli`, `copilot`, `antigravity`, `gemini` and `direct`. For `direct`, supply both `TERNLET_VISION_BASE_URL` and `TERNLET_VISION_MODEL` and use the endpoint's existing authentication environment. The direct test explicitly enables image input for that run.
