{"title":"Trust an application for one session","summary":"Let an agent make a series of routine edits in an application you know, then narrow or revoke access.","keywords":["repeated approvals","trust for browser session","revoke","website","application scope","saved rules","editing","Kinetic Studio","YOLO mode","turn off YOLO","Antigravity"],"related":["agents/permissions","agents/reviews","privacy","webmcp/page-tools"]}

When an agent is drawing a model, approving every small change can interrupt the work. Application trust lets it make eligible edits with the tools the site has registered. Start with a single browser session.

## Try a short editing session

1. Open a familiar web application with a blank project. Wait for its tools to appear in **Page tools**. Choose your agent.
2. Open the shield beside **Send**. Check the application address carefully. On GitHub Pages, different project paths can have different permissions.
3. Choose **Trust for browser session**. This records the application and switches this chat to **Trusted**.
4. Ask for a small change, such as placing two shapes in your project. Inspect the result. For an explanation of the decisions, open **Manage permissions… → Activity**.

A session rule can apply in other authorized tabs for that provider until you close this Ternlet instance. A new chat needs Trusted mode or a suitable Custom setting to use application trust for ordinary edits.

> **Note** Newly registered or changed tools may need fresh approval. Sending local data, installing code or performing a destructive action can still prompt you.

## Use YOLO for one app and chat

YOLO lets the agent use the app’s current website tools across follow-up prompts. It can send local information, delete data or publish changes without another review. Only use it when you accept those risks. For one tool, consider [Always · chat](agents/reviews) instead.

1. Outside Ask mode, check the agent and address on the review card. Open **YOLO** and choose **Allow and enable YOLO** to approve this call and future calls.
2. To enable it before a request, open the shield on an eligible page and choose **Enable YOLO for this app and chat**. The shortcut appears when the application address fits in the menu.
3. On the current app, the shield reads **YOLO**. Open it and choose **Turn off YOLO** to return to the previous mode. For another target tab, use **Manage permissions… → Rules → Revoke** in the requesting chat.

The grant ends when the live conversation, document or registered tool set changes. Blocks, website confirmations and separate provider requests still apply. YOLO gives no extra access to files, clipboard, navigation, form submissions or custom JavaScript.

## End or narrow trust

Open **Manage permissions… → Rules** and filter by application or agent. Choose **Reads only** to keep read access or **Revoke** to remove the grant. Check other matching rules and the current mode too.

For lasting restrictions, use **Block tool** or **Block application** for the agent, or **Access → Block for all** for a broader site block. Review saved grants before unblocking because they can still be present underneath a block.
