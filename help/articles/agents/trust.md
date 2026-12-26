{"title":"Choose how much to trust a site","summary":"Let an agent make a series of routine edits in an application you know, then narrow or revoke access.","keywords":["repeated approvals","trust for browser session","revoke","website","application scope","saved rules","editing","Kinetic Studio","YOLO mode","turn off YOLO","Antigravity","Turbo","Turbo mode"],"related":["agents/permissions","agents/reviews","privacy","webmcp/page-tools"]}

Use the shield in the agent panel or an installed site extension to switch between **Do not trust**, **Balanced** and **YOLO**.

## Try a short editing session

For routine edits in Balanced, open a familiar app and choose **Manage permissions… → Access → Edits this session**. This applies to the agent’s current tools on that app across authorized tabs until you close this Ternlet instance. Check **Activity** for decisions. Sensitive data, changed tools and uncertain effects can still require review.

## Use YOLO for one app and chat

1. Open a site you know and wait for its tools to appear. Check the site address and the selected agent. On GitHub Pages, different project paths can have different permissions.
2. Choose **YOLO** from the shield beside **Send** or in the installed extension. On an eligible agent request, choose **YOLO → Allow and enable YOLO**. On a supported extension request, **YOLO** also runs the waiting call.
3. Check that the shield shows **YOLO**. Select **Balanced** or **Do not trust** to stop. For a different target tab, use **Manage permissions… → Rules → Revoke** in the requesting chat.

YOLO covers the app’s current website tools across follow-up prompts, including [supported saved read scripts](extensions#read-the-main-article). They can send local information, delete data or publish changes without another review. For one tool, consider [Always · chat](agents/reviews) instead.

The grant ends when the live conversation, document or registered tool set changes. Blocks, website confirmations and provider requests still apply. YOLO gives no extra access to files, clipboard, navigation, form submissions or code installation. For Antigravity’s own provider-side prompts (such as its shell and file tools), use **Turbo (skip provider prompts)** in the shield menu or model menu for that live chat instead.

## End or narrow trust

Open **Manage permissions… → Rules** and filter by application or agent. Choose **Reads only** to keep read access or **Revoke** to remove the grant. Check other matching rules and the current mode too.

For lasting restrictions, use **Block tool** or **Block application** for the agent, or **Access → Block for all** for a broader site block. Review saved grants before unblocking because they can still be present underneath a block.
