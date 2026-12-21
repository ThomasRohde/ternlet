{"title":"Choose agent permissions","summary":"Decide which actions can run automatically and which ones you want to review.","keywords":["shield","Ask","Balanced","Trusted","Custom","access","approval","rules","grant","agent permissions","permission mode","asked to approve","keep asking me","repeated approvals","review edits","review permissions"],"related":["agents/trust","agents/reviews","privacy","agents/folders"]}

Open the shield beside **Send** to see how Ternlet handles tool requests in this conversation. For a first task, start with **Balanced**. Choose **Ask** if you want to check even routine website reads.

![The shield menu beside Send with Balanced selected and Manage permissions below the four modes](assets/shield.png)

## Pick a mode

- **Ask** prompts you to review ordinary browser, website and shared file reads as well as changes.
- **Balanced** lets an agent read available pages and shared material. It usually asks before website changes unless a specific edit rule applies. Eligible changes to the agent’s own generated files can run automatically.
- **Trusted** also lets eligible edits run in [applications you trust](agents/trust) and folders shared with **Allow changes**. Selecting this mode alone gives no new application access.
- **Custom** lets you choose categories individually. These switches apply to chats using Custom in this profile. Check **Rules** for exceptions.

Destructive actions, sensitive operations and sending local information to a website can still require review or be refused. A blocked tool or read-only folder stays restricted in every mode.

In **Manage permissions…**, press `F1` for help with the current page. **Access** opens this guide, **Rules** opens [application trust](agents/trust), and **Activity** explains [how to review a request](agents/reviews).

If an installed extension keeps asking to **Run saved JavaScript** when you open a story, review [trusted reads](extensions#load-stories-automatically) in the extension. This choice is separate from the chat’s permission mode.

## Change the default

Open **Manage permissions… → Access**. The conversation can have its own mode or **Inherit** the default for its agent, then the profile default. A fresh profile starts in Balanced.

## Check three controls

1. **Tools** in the message box determines what the agent can request. The page, document or folder must also be available.
2. **Agent permissions** determines which of those calls need your approval. Choosing a chat mode turns off YOLO. Other grants stay in place.
3. **Provider mode**, when available in the model menu, controls the external agent’s own behavior. An agent may have independent tools and permissions.

## Why am I being asked to approve this?

Open **Manage permissions… → Activity** in that conversation and check the latest task. If Ternlet keeps asking you to approve edits, check the target application, selected provider and tool definitions. A new tool or changed destination can need fresh approval. Read [how application trust works](agents/trust) before granting ongoing access.

If a follow-up prompt starts asking **Send arguments** even in Trusted mode, the chat has handled local information. You can [allow one tool for the chat](agents/reviews) or [enable YOLO for this app and chat](agents/trust). Both choices can send local data without another prompt. They are unavailable in Ask mode.

An agent can search the bundled Help articles without a browser access prompt. These read-only lookups have no access to personal data.
