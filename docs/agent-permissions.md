# Agent permissions

Open the shield beside Send in the agent composer. It shows the permission mode for this chat. For most tasks, start in **Balanced**. To work through a series of edits in a familiar application, check its address in the menu and choose **Trust for browser session**.

| Control | What it changes |
| --- | --- |
| **Tools** beside the attachment button | Which browser, website, file, document, generated file and clipboard capabilities the agent can request. The related tab, folder or document must also be available. |
| **Agent permissions** in the shield menu | When Ternlet can run a tool within that access. The same panel opens from **Tools → Agent permissions** or the settings button under WebMCP in site information. |
| **Provider mode** in the model menu | How the selected external agent operates, if it offers modes. Independent access to commands, other servers or files remains under that provider's control. |

## Choose a mode

Select a mode in the shield menu to change the current conversation. Under **Manage permissions… → Access**, use **Inherit** to return to the agent default, then the profile default. The profile starts in Balanced. Selecting Trusted alone gives no application a grant. A trust command both records the selected application and switches this chat to Trusted. For future chats, select Trusted again or set an appropriate default.

| Within existing access | Ask | Balanced | Trusted | Custom |
| --- | --- | --- | --- | --- |
| Ordinary browser, website and shared local reads | Review | Automatic | Automatic | Three independent switches |
| Ordinary website changes with no matching grant | Review | Review | Review | Review |
| Ordinary website changes covered by an explicit edit rule | Review | Automatic | Automatic | Automatic |
| Ordinary changes covered only by application trust | Review | Review | Automatic | Enable **Ordinary edits in trusted apps** |
| Create or edit generated files within their managed workspace | Review | Automatic for eligible changes | Automatic for eligible changes | Generated files switch |
| Create or patch inside a user folder set to **Allow changes** | Review | Review | Automatic for eligible changes | Folder edits switch |
| Changes in **Ask before changes** | Review | Review | Review | Review |
| Changes in **Read only**, unavailable capabilities or matching blocks | Block | Block | Block | Block |
| Destructive, sensitive, external or uncertain website tools | Review or refuse | Review unless covered by a live exception | Same as Balanced | Same as Balanced |
| Navigation and privileged operations | Review or refuse | Review or refuse | Review or refuse | Review or refuse |

Custom switches are profile preferences for chats using Custom. An explicit read rule or application trust can enable ordinary reads when the general website reads switch is off. Review the saved exceptions under **Rules**. Changing mode does not delete a grant. Choose **Revoke** if you no longer want it.

## Review a request

Press **Ctrl+I** to focus the first waiting review, then use **Tab** and **Enter** to inspect details or choose an action. Otherwise Ctrl+I focuses the composer. For another conversation, use **Ctrl+Shift+K → Review**. The card belongs to the requesting conversation and names the actual target tab. A tab title, description or provider label can be supplied by an untrusted source. Check the address and proposed data.

- **Deny** or **Allow once** answers one outstanding request. The details show arguments, the proposed script or the file path and diff as applicable. Page through long proposals. If a provider or the file engine marks its own preview as partial, request smaller steps before approving.
- **Always** saves a one-tool rule for ordinary reads or edits. **Allow reads** or **Allow edits** offers task and conversation choices for one tool and session or saved rules for the application.
- **Always · chat** on a local information review allows future arguments to the same tool for the same effect (read, edit or uncertain). This can include information the agent obtains later.
- **YOLO → Allow and enable YOLO** approves the pending call and the current application tools for this agent and live chat. The shield also offers **Enable YOLO for this app and chat** for short application addresses. This includes local data, destructive operations, external actions and uncertain effects. Check the destination first. Use **Turn off YOLO** in the shield, choose a chat mode or revoke the grant in **Rules**. Other grants remain in effect.
- **Block tool** and **Block application** save a restriction for this agent. To block the site across providers, external MCP and built-in Canvas, use **Access → Block for all**. An existing grant can remain underneath a block. Check **Rules** before unblocking.
- A separate **Provider request** means the provider controls that operation. Ternlet cannot verify its destination as a local tool. Choices depend on the adapter. A provider-session choice belongs to that provider connection and can end when the connection restarts. See [Provider permissions](agent-permission-providers.md).

Both live exceptions require an identified agent, a verified application, the same target binding and matching registered definitions. Neither applies in Ask, to declarative or auto-submit forms, custom tools, built-in Favorites or Canvas, navigation, independent provider requests or local operations.

### How long does a choice last?

| Choice | Ends or changes when |
| --- | --- |
| Once | This exact call completes, times out, is cancelled or becomes stale. No reusable authorization remains. |
| This task | The active prompt ends. A retry or a new message starts a new task. |
| Conversation | The live chat ends or is replaced. A saved transcript has no live grants. |
| Browser session | This Ternlet instance closes. The same agent can use the rule in other authorized tabs in this profile. |
| Always or Block | Revoke the rule in this profile. An ordinary grant covers the approved tool definitions and provider. A block follows its application or tool name even after re-registration. |

Task and conversation permissions also require the same requesting tab, agent, live conversation and target registration set. They do not transfer to a duplicate tab or a new document. Agent rules distinguish providers. Direct API and Custom ACP also use a configuration revision, so changing the recipient through Settings can require a new grant. No endpoint, API key, argument or credential is stored in a permission rule.

## Inspect and revoke

Open **Manage permissions…**. Press **Esc** to return to the composer. If a question arrives, use **Review waiting requests**.

- **Access** shows the effective mode, current application, eligible tool exceptions, workspace controls and any separate Canvas binding. Choose **Limit new rules** when a narrower directory is available. The selector shows the default application scope. Use the full address in Access for long scopes.
- **Rules** filters by this application, this agent or blocked rules. Choose **Revoke**, **Unblock** or narrow application trust to **Reads only**. Revocation retires matching pending operations. Other grants and mode defaults can still apply. Stopping or revoking cannot reverse an operation the destination already performed.
- **Activity** explains decisions for the latest task in this conversation. It counts provider questions and verified handoffs separately from actual calls. The last 20 explanations stay in memory. They omit arguments, document content, URLs and provider text. Counts describe decisions, including attempts that were later declined or failed. Check the tool result for success.

To withdraw a folder, use **Workspace access → Revoke access**. To withdraw a document, open the file controls. Use the original provider to manage any independently granted provider permissions.

## Try a modelling session in Kinetic Studio

1. Open a [new Kinetic Studio project](https://thomasrohde.github.io/kinetic-studio/?new=1) in a regular tab and wait for its tools. Start a fresh conversation, choose Antigravity and leave website tools enabled.
2. Open the shield. Confirm **thomasrohde.github.io/kinetic-studio** and choose **Trust for browser session**. The project is distinct from `thomasrohde.github.io/ternlet/canvas/`. A check icon indicates active trust. Opening the shield shows the application scope.
3. Ask the agent to build a bicycle. Keep local files out of this demonstration so each call can be evaluated as an ordinary modelling operation.

> Use only this blank Kinetic Studio tab's WebMCP tools. Create a detailed model of a professional Tour de France racing bicycle. Include the frame, spoked wheels, drivetrain, drop handlebars, saddle, realistic materials and a suitable camera. Inspect and validate your work and refine the result. Work in a few batches and report the final object count and validation. Do not remove anything, export, navigate, access files or run shell commands.

4. Look for completed inspection, geometry, scene edit and validation calls. Open **Manage permissions… → Activity**. On a supported Antigravity connection, provider requests appear as forwarded and ordinary modelling calls run without another question. A removal inside a batch, an export, a change to an unknown tool or a site confirmation can interrupt the task.
5. Under **Rules → This app**, revoke the trust grant. New edits will need review unless you separately allowed them. Choose **Use default** in the shield menu to return to the inherited mode.

Studio 2.0 can name a shared material with `shareAs`. Ternlet treats this as a possible transfer. Review the arguments before approving once. See the [measured results](agent-permission-verification.md) and [fixture instructions](../tests/permissions/kinetic.md).

## If the same question keeps appearing

| What you see | Check |
| --- | --- |
| A read asks every time | Check Ask mode, Custom switches, the registered definition and whether the operation carries contradictory or uncertain arguments. A declared read can still send data. |
| Trusted asks about an edit | Confirm the application address and agent, a live trust or edit rule, and the current registration. A rule for one tool never covers a sibling. A new task, restored chat or reload can expire a temporary grant. |
| An outgoing data review | This conversation handled local information. Inspect the destination and exact payload. For unrelated web work, use a fresh chat without private context. |
| A provider asks separately | Inspect **Provider request**. A different adapter version, independent action or existing provider restrictions can prevent forwarding. Do not enable bypass modes. See the [provider matrix](agent-permission-providers.md). |
| A site refuses a tool or a confirmation appears on the page | Enable the site's own access if appropriate. Page controls, sign-in and gesture requirements remain independent. Check the actual target tab. |
| A request vanished | Stop, timeout, revocation, navigation and tool replacement retire requests. Check the tool result and the destination before retrying. An external provider may time out first. |
| Rules cannot be saved | Ternlet warns about failed writes. Failed positive rules do not authorize a call. A new restriction can protect only the running instance until it can be saved. If the profile cannot be read, browser calls are unavailable. Check profile storage before continuing. |

## How the checks fit together

1. **Capability and ownership.** The private turn gate checks the requesting agent, tab access, live document and enabled groups. Ternlet resolves the destination before deciding. A tool name, provider summary or visible tab cannot grant access. Private file and document tools never appear on the public endpoint. A profile setting controls public browser reviews separately from any chat override.
2. **Restrictions.** Unavailable capabilities and denials take precedence. Site-wide and agent-specific blocks win over grants. Built-in tool, folder and document checks can further restrict an operation.
3. **Required review.** Sensitive outgoing arguments need review unless covered by explicit live sharing or YOLO permission. Navigation keeps its own review. Tool metadata, destructive or external effects, ambiguous requests and specialized checks can require confirmation. Ask cannot weaken a block. Neither a user-approved tool definition nor a read hint proves what a website will do.
4. **Mode and rules.** After those checks, Ask reviews each operation. Eligible explicit grants apply within their scope in the other modes. Changes to a saved definition require a fresh decision. Mode defaults apply to remaining ordinary calls.
5. **Execution.** Only the pending operation receives its answer. The scheduler checks ownership, capabilities, document and registration again when it can dispatch. File version, digest and confinement checks run at the file boundary. A forwarded ACP question carries no approval to this step.

### Site identity and migration

Ternlet uses the controller's committed and current HTTP(S) addresses. Ordinary sites use the exact origin including any non-default port. GitHub Pages, GitLab Pages, Codeberg Pages and selected Google, Outlook and Atlassian hosts use an application path. Both addresses must agree. On a project host the root alone is insufficient. Supported directory choices narrow new rules one more level when both addresses are inside a simple directory name.

Paths preserve case, compare complete segments and ignore query, fragment and the trailing slash. `/studio` includes `/studio/part` and excludes `/studio-copy`. The parser normalizes unreserved escapes and rejects ambiguous separators, malformed encodings, credentials and dot segments. A same-document history change cannot establish trust in a sibling project. These scopes separate automatic permissions. Applications on one web origin can still share web storage and other browser resources.

The WebMCP bridge checks the exact controller URL immediately before starting an invocation, including after any wait for tools. That check includes the query and fragment. Blocks also suppress the matching page in tab discovery and new page context. A profile block applies to external MCP clients and connected Canvas views. It cannot withdraw information already shared.

Session and saved positive rules capture the names and fingerprints of the registrations present when approved. A fingerprint covers the source, name, description, schemas, annotations and submission behavior. A live call also needs its exact registration ID. A website can change its implementation without changing its declarations. Limit trust to applications and providers you know. For custom tools the app binds the code digest and requires review of custom execution.

Existing `deniedOrigins` keep blocking, including previous case-insensitive matches. Earlier `approvedOrigins` are inactive. Under **Rules**, remove them or open a matching application and choose **Only this app · Reads**. An earlier `autoApproveReadonly` value of false selects Ask. New profiles use Balanced. The profile stores rules and mode preferences. Chats retain their existing content under the [storage policy](storage.md), without pending approvals or live permission grants.

### Local and privileged decisions

- A folder needs a native user selection. Moving, clearing, deleting or replacing an entire existing user file always asks or fails. Managed artifacts have separate version checks and opening remains a user action. A document share expires when the document is replaced or reloaded. Each local WebMCP invocation needs its own review. See [file security](agent-file-security.md).
- Agent clipboard access starts disabled. A one-time review covers plain text at approval time. User-initiated paste is independent. A conversation that handles local information keeps disclosure checks even after application trust. InPrivate and local-file tabs stay outside website access.
- Installing JavaScript, modifying site or global skills, destructive Favorites actions and Browser Designer changes keep their privileged checks. Connected **built-in Canvas** views need a [separate document and site binding](canvas/connections.md). A connected operation that cannot run under that policy is refused. The public Canvas website is a separate application.

Source entry points include the [policy](../crates/app/src/permissions.rs), [effect classifier](../crates/app/src/permissions/effects.rs), [native coordinator](../crates/app/src/browser/consent.rs), [application scope parser](../crates/webmcp-protocol/src/permissions.rs), [read checks](../crates/mcp-hub/src/read_review.rs) and [provider choices](../crates/agent-host/src/permission.rs).
