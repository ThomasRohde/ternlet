{"title":"Choose agent permissions","summary":"Decide which actions can run automatically and which ones you want to review.","keywords":["shield","Do not trust","Ask","Balanced","Trusted","Custom","access","approval","rules","grant","agent permissions","permission mode","asked to approve","keep asking me","repeated approvals","review edits","review permissions","Turbo","Turbo mode","YOLO"],"related":["agents/trust","agents/reviews","privacy","agents/folders"]}

Use the shield beside **Send** or in an installed site extension’s header. Both show the same choice for this tab. You can also choose a level directly on a supported extension request.

![The shield menu with Do not trust, Balanced and YOLO above Manage permissions](assets/shield.png)

## Pick a mode

- **Do not trust** asks before each tool call, even a previously allowed read. It pauses automatic loading of saved reads. Choose **Deny** to refuse a request.
- **Balanced** is the default. Agents can read available pages and shared material. Changes usually need approval. Saved rules, including a reader’s [trusted scripts](extensions#load-stories-automatically), still apply.
- **[YOLO](agents/trust#use-yolo-for-one-app-and-chat)** lets the agent and installed extensions use eligible tools on the current site without asking again. This includes supported saved read scripts. Tools can send local data, publish changes or delete work. Choose **Balanced** to stop.

YOLO ends with the live chat, document or tool set. Blocks, installation reviews, file access limits and separate provider prompts still apply.

In **Manage permissions…**, press `F1` for help with the current page. **Access** opens this guide, **Rules** opens [application trust](agents/trust), and **Activity** explains [how to review a request](agents/reviews).

## Change the default

Open **Manage permissions… → Access**. Select **Use defaults** to remove a chat override. A new chat uses the agent’s default, or the profile default when the agent is set to **Inherit**. You can choose YOLO only on an eligible site. Older Trusted and Custom settings appear under Balanced and keep their existing exceptions until you change them.

## Check three controls

1. **Tools** in the message box determines what the agent can request.
2. The shield determines which calls need approval. Open **Manage permissions… → Rules** for individual exceptions.
3. **Provider mode** in the model menu controls the external agent’s own behavior. For Antigravity, you can also toggle **Turbo (skip provider prompts)** for the current chat from the shield menu (**Antigravity · This chat**) or the model menu. Selecting **YOLO** does not change provider mode or enable Turbo automatically.

## Why am I being asked to approve this?

A **Provider request** titled **Fetch** means Claude Code wants to [read a web page directly](agents/providers#search-the-web-with-claude-code). It asks each time, in every mode. Its web searches run without a question, also in **Do not trust**.

Open **Manage permissions… → Activity** for agent decisions. If **Send arguments** appears on follow-ups, the chat has handled local information. You can [allow one tool for the chat](agents/reviews) or choose [YOLO for this app and chat](agents/trust). Both can send local data without another prompt.

For **Run saved JavaScript** in a reader, see [how to open the main article](extensions#read-the-main-article).

An agent can search the bundled Help articles without a browser access prompt. These read-only lookups have no access to personal data.
