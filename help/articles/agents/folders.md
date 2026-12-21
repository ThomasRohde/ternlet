{"title":"Work with a project folder","summary":"Give a conversation permission to read a project or propose edits, then withdraw that access.","keywords":["workspace","directory","folder grant","Read only","Ask before changes","Allow changes","revoke access","diff"],"related":["agents/permissions","agents/reviews","agents/generated-files","privacy"]}

Use a workspace folder when an agent needs to read current files across several messages. If you only need a finished report from the agent, try [generated files](agents/generated-files) without sharing a folder.

## Start with a small folder

1. Choose **+ → Add workspace folder…** in a regular conversation.
2. Select the smallest folder containing your project. Check its contents, including subfolders.
3. Choose **Read only** for an initial review. Ask the agent to list the relevant material and explain what it plans to change.

A conversation supports up to eight folders. The folder indicator shows existing grants and lets you change them.

## Choose how edits are handled

- **Read only** permits inspection, searches and reading. It blocks changes.
- **Ask before changes** lets you review each proposed change.
- **Allow changes** makes routine edits eligible for approval. Balanced normally asks before changing your files. Website YOLO gives no additional folder access.

Moving, deleting, clearing or replacing an entire existing user file requires a separate decision even with changes allowed. The review card shows a relative path and, for text edits, the differences. Ask for a smaller change if the preview is partial.

## Finish the work

Open the folder indicator and choose **Revoke access**. Revoking stops the active turn and withdraws the folder permission. Existing edits remain on disk. A restored conversation needs a new grant before it can use the folder again.

> **Privacy** Website trust is separate from folder access. An installed agent program may also have its own permissions outside Ternlet.
