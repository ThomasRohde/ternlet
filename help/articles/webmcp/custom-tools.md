{"title":"Create a custom tool or site skill","summary":"Ask an agent to propose a reusable page action and keep site-specific guidance with it.","keywords":["generate tools with AI","custom WebMCP","site skill","global authoring skill","cached tools","JavaScript source","use native tools","refine"],"related":["webmcp","webmcp/page-tools","agents/reviews","troubleshooting/websites"]}

A **custom tool** is code that can run on a matching page. A **skill** is written guidance for an agent. If the task only needs a reminder about the meaning of a column, start with a site skill.

## Request a small tool

Open a regular page you trust. In **Page tools**, look for **Generate tools with AI** when the page offers no tools, or describe the task in the agent panel. Try a read-only request on a public catalog.

```prompt
Propose one read-only tool for the visible catalog. Return each displayed item’s name and price, preserving the currency. Explain the scope and show the proposed code for review. Avoid changing the page or following links.
```

Read the proposed script, site address and scope before installing. Decline if you cannot verify what it does. Inspect **JavaScript source** on a saved tool and use **Refine** to request a change.

In Balanced, an installed extension can [remember specific reads](extensions#load-stories-automatically). Those saved approvals apply only to that installation. [YOLO](agents/trust) also lets the agent use eligible saved read scripts in this chat. Code installation still requires review.

## Choose a tool set

When a site adds its own native tools, Ternlet normally prefers them. **Use custom** explicitly selects the saved set for that site scope. **Use native tools** archives the custom set so you can switch back without deleting it.

## Keep a useful lesson

Open **Settings → Skills & Cached Custom Tools**. Choose **Edit Active Site Skill** to record something specific to this site, then **Save Site Skill**. Check the displayed scope before saving. Keep the **Global Authoring Skill** for guidance that applies across sites in this profile.

> **Privacy** Saved guidance can be read in later tasks. Keep private details and credentials out of it.
