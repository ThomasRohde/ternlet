{"title":"When an agent won’t respond","summary":"Check the connection, queue, model choice and requests waiting for you.","keywords":["failed","stuck","no provider","sign in","quota","reconnect","ask ternlet","queued","timeout","model unsupported","retry","Ask Ternlet unavailable","wrong provider","switch provider"],"related":["agents/setup","agents/parallel-agents","agents/reviews","agents/providers"]}

Press `Ctrl+Shift+K` before sending the same prompt again. The **Agents** overview can tell you whether the task is waiting, paused, working or interrupted.

## A task appears stuck

- **Queued** means the task is waiting for capacity. Check the limit in **Settings → Parallel Agents**.
- **Review** takes you to the request. Check the actual site, operation and any in-page confirmation.
- A page tool can show **Running** while it waits for an earlier tool in the same tab. Open **Trace** in **Page tools** to see which one is running.
- **Paused** can mean the page changed destinations. Check the new address before choosing **Continue**.
- **Failed or interrupted** calls for a look at the page and the last result before retrying. Use **Restore prompt** when offered to review the request first.

## A model won’t connect

Confirm that an installed agent can start and is signed in. Restart Ternlet after installing a program. Try **Refresh models** and select an available model. For Codex, **Reconnect** starts a fresh session. Check any account or usage message from the provider.

For Direct API, verify the base URL, model and provider settings. If a text question works but an image fails, check **Vision** support. If tools fail, confirm that both the model and endpoint accept tool calls.

## Approvals keep appearing

Open **Manage permissions… → Activity** for the latest decisions. Check whether a tool changed, a rule expired, a different provider is active or a new site is involved. A separate **Provider request** follows that provider’s controls. For Antigravity, you can enable **Turbo (skip provider prompts)** in the shield menu or model menu for the current chat to launch `agy acp` with `--dangerously-skip-permissions`.

If you see **Send arguments** on every follow-up, the chat has handled local information. Even a trusted site can receive private data through a tool call. Review [Always · chat](agents/reviews#send-arguments-after-handling-local-information) for a single tool or [YOLO](agents/trust#use-yolo-for-one-app-and-chat) for the application.

## Ask Ternlet is unavailable

Use a regular Help tab. **Ask Ternlet** uses the provider selected for that tab. Changing another tab or the default for new chats leaves this choice in place.

1. Close the question dialog. In the same Help tab, press `Ctrl+K` and search for your provider.
2. Choose the matching entry under **Switch AI Agent**. For example, choose **Use OpenAI Codex** if that’s your configured agent.
3. Reopen **Ask Ternlet** and check the recipient before sending. With Direct API, check the displayed model and server too.

Choose **Provider setup** for connection instructions. You can [search Help offline](getting-started#find-your-way-back) while a provider is unavailable or when browsing InPrivate.
