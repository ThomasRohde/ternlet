{"title":"Review an agent request","summary":"Check the destination, proposed action and duration of an approval before you decide.","keywords":["Allow once","Always","Always chat","Send arguments","local information","geometry_eval","Deny","approval card","provider request","waiting","block","Continue","permission prompt","Activity"],"related":["agents/permissions","agents/trust","agents/parallel-agents","agents/documents"]}

Press `Ctrl+I` to reach a waiting review. For a request in another conversation, press `Ctrl+Shift+K` and choose **Review**. A request can affect a different tab from the one where the chat started.

## Read the card

1. Check the provider and target address. A page can choose its own title, so look at the address even if the title seems familiar.
2. Expand the details. Read the arguments, script or proposed file changes. If a preview is incomplete, ask for a smaller change first.
3. Check what information would leave your device. A search address or website tool can contain data from a local document.
4. Choose **Deny** or **Allow once**. Use `Tab` and `Enter` to move through options with the keyboard.

If another tool is still running in that tab, the approved call waits for it. Ternlet checks the page and the tool again before it starts. If either changed, the call does not run and the agent has to ask again.

## Decide how long

On an ordinary website review, **Always** saves permission for this agent to use this tool for the same kind of action in this app. **Allow reads** or **Allow edits** offers more choices. Check whether the option covers one tool or the application’s registered tools.

- **This task** ends when the current prompt finishes.
- **Conversation** ends with the live chat. Restoring saved text does not restore this grant.
- **Browser session** ends when this Ternlet instance closes.
- **Always** remains until you revoke it. Changes to tool definitions or the provider can require new approval.

## Send arguments after handling local information

Even a read can send data to a website. After a chat handles local information, Ternlet asks about outgoing arguments on later prompts too. Check **Data to send** before deciding.

On eligible requests, **Always · chat** lets this agent send future arguments, including local information, to this tool for the same kind of operation. For example, approving a read with `geometry_eval` leaves other Kinetic Studio tools subject to review. A new chat, reload or change to the registered tools ends that permission.

To allow the app’s current website tools and eligible saved read scripts, select **YOLO → Allow and enable YOLO**. This can share local information or delete work. [Switch back to Balanced](agents/trust) or revoke a grant in **Manage permissions… → Rules**.

## Recognize other questions

A **Continue** prompt after navigation asks whether the task can work at its new destination. A subsequent action there can need a separate decision. A **Provider request** comes from the external agent, whose controls and durations may differ. For a **Fetch** request from Claude Code, read the whole address. Text after `?` can carry information from your page or files.

Open **Manage permissions… → Activity** for recent explanations. A permission decision tells you whether a call could run. Check its result to see whether it succeeded.
