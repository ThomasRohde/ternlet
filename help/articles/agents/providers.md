{"title":"Choose a provider","summary":"Compare installed agents, a direct model connection and a custom agent program.","keywords":["Direct LLM API","Anthropic","Claude Code","Codex","Gemini CLI","GitHub Copilot","Antigravity","Turbo","Turbo mode","dangerously-skip-permissions","Custom ACP","Ollama","endpoint","Vision"],"related":["agents/setup","agents/attachments","troubleshooting/agents","privacy"]}

Press `Ctrl+K` and search for the provider name to select it in the current tab. The menu shows Ternlet’s connection options. Availability depends on your installed software, account and chosen model.

## Installed agents

- **OpenAI Codex** can connect through `codex-acp` or the Codex command-line program.
- **Claude Code** can use `claude-agent-acp` or the installed Claude command-line program. With both installed, the adapter runs your installed Claude Code, so its version decides which models you can pick. If a new model is missing, update Claude Code and reconnect.
- **Antigravity**, **GitHub Copilot** and **Gemini CLI** use their installed programs in ACP mode. ACP is the protocol Ternlet uses to exchange messages and tool requests with an external agent. Check whether your version and account support that connection.
- For **Antigravity**, open the model menu and choose **Provider permissions · This chat → Turbo (skip provider prompts)** to launch or reconnect `agy acp` with `--dangerously-skip-permissions` for the current conversation. Turbo shows in the model button while active and resets when you start a new chat or switch providers. Ternlet’s permission shield still governs browser and website tools separately.

## Connect directly to a model

1. Open **Settings → Agent Profiles & External MCP Bridge**.
2. Under **Direct API & Custom ACP**, choose **Use Claude** for the native Claude preset, which fills in Opus 5.6, or enter the base URL for an OpenAI-compatible service. A local Ollama example is `http://localhost:11434/v1`.
3. Enter a model available on that endpoint. If the service requires a key, enter it in the designated field. Choose **Save**.
4. Return to a regular tab and choose **Use Direct LLM API** in `Ctrl+K`. Check **Tools** for **Vision** and **Model tools**. Enable only capabilities the model and endpoint accept.

Changing the server origin clears the previous key in Settings. Confirm the recipient before entering a new one.

## Use another ACP program

In the same settings section, enter the **Custom ACP Command**, any arguments and required environment values. Save and select **Custom ACP**. Use only a program you trust to run under your Windows account.

> **Privacy** An external agent can have independent access to files, commands and services. Its **Provider mode** and Ternlet’s [permission mode](agents/permissions) control different operations.
