{"title":"Compare pages with @tab","summary":"Give one agent access to the other pages it needs while keeping your place.","keywords":["context","attach open tab","@tab","compare","tabs","Active Tab Only","All Tabs Namespaced","target"],"related":["agents/parallel-agents","agents/attachments","agents/reviews","privacy"]}

Use **@tab** when one answer needs evidence from several pages. If each page needs its own independent task, try [parallel agents](agents/parallel-agents).

## Compare two options

1. Open two public pages in separate regular tabs, such as two ferry schedules.
2. Return to the first page. Press `Ctrl+I` and choose **+ → Attach open tab (@tab)…**. Select the second page.
3. Check the attached item and send a question that identifies both sources.

```prompt
Compare the first three Saturday departures shown on these two pages. For each option, list departure, arrival and journey time. Include the source page and flag any missing times. Don’t make a booking.
```

You can read another page while the agent works. An embedded task remains tied to its starting tab. Attaching a tab lets the agent read that page without switching you to it.

## Check the access policy

Under **Settings → WebMCP Engine & Permissions**, **Active Tab Only** limits the embedded task to its regular starting tab plus regular tabs you attach. **All Tabs (Namespaced)** also permits explicit requests to other regular tabs.

If an attached tab leaves the authorized site or path, its attachment grant ends. A new destination can need confirmation. Check the address before continuing.

## When a tab is missing

The picker needs another eligible tab. InPrivate tabs, local files and built-in Help pages stay out of the list. For a local document, [attach a snapshot](agents/attachments) or [share the open document](agents/documents). For a handbook question, a compatible agent can [look up the guide directly](agents/prompts#ask-about-ternlet).
