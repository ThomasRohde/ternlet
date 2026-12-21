{"title":"Connect an agent","summary":"Select Codex or another provider, load available models and test a conversation.","keywords":["Connect Codex","configure","OpenAI","Claude","provider","sign in","models","effort","thinking","API key","Ctrl+I","switch agent","change provider","help tab"],"related":["getting-started/first-agent","agents/providers","agents/permissions","troubleshooting/agents"]}

A **provider** is the program or service that answers your question. A **model** is the choice within that provider. Ternlet can connect to an installed agent or use an API endpoint you configure.

## Connect Codex

1. Make sure the Codex command-line program is installed and signed in under your Windows account. If you just installed it, restart Ternlet so it can find the program.
2. Open a regular tab. Press `Ctrl+K`, type `Codex` and choose **Use OpenAI Codex**. Press `Ctrl+I` to reach the agent panel.
3. Open the model menu near the message box. Choose **Connect to load models** if it appears. If you have a saved list, **Refresh models** checks for changes. Neither command sends a chat message.
4. Choose an available model and reasoning level if offered. Send a short question about a public page and check the response.

## Choose a different provider

Press `Ctrl+K` in the tab where you want to use the provider. Search for its name and look under **Switch AI Agent**. For [Ask Ternlet](getting-started#ask-ternlet), make this choice in the Help tab.

Switching providers ends the tab’s current agent session. Ternlet saves an existing regular chat to history and starts a fresh conversation. Live folder and document grants reset. Check any attachment drafts before sending to the new provider. To keep an existing task running, choose the second provider in another tab.

For Claude Code, Copilot and other installed programs, check that the corresponding program is available and signed in. For a service or local model, follow [Choose a provider](agents/providers).

## Set your preference

In **Settings → Parallel Agents**, choose **Default provider for new conversations**. Existing regular tabs keep their own choices. Different providers can work side by side.

[Open Settings](action:settings)

> **Note** A saved model menu can be available offline. Sending a prompt still requires an available provider and can count toward your account’s usage.
