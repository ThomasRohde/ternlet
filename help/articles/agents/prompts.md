{"title":"Prompts to try","summary":"Copy a starting point for research, comparison, editing or a personal dashboard.","keywords":["templates","examples","what can I ask","prompt ideas","copy","summarize","research","ternlet_help_search","ternlet_help_read","agent help","handbook","manual"],"related":["getting-started/first-agent","agents/tab-context","agents/generated-files","canvas/first-canvas"]}

Give the agent a source, a task and a way to check the result. Copy an example into the appropriate chat and edit it before sending. Copying a prompt leaves you in control of when it runs.

## Ask about Ternlet

With **Tools → Browser** enabled, a compatible embedded agent can find installed guides with `ternlet_help_search` and read one with `ternlet_help_read`. These read-only tools work without opening or attaching a Help tab. To ask in a separate session, use [Ask Ternlet](getting-started#ask-ternlet).

```prompt
Check the installed Ternlet Help. How do I work with multiple agents, and how can I stop one task without interrupting the others? Link the relevant guides.
```

## Understand a long page

Open a page with a policy, event announcement or product description.

```prompt
Summarize this page in five short points. Separate confirmed details from open questions. For dates, prices and exceptions, quote the exact wording so I can check it.
```

## Compare two choices

Use **+ → Attach open tab (@tab)…** to add the second page.

```prompt
Compare these two trips in a table. Include total travel time, changes, price and refund terms. Mark missing information as unknown. Leave all booking forms untouched.
```

## Check a document

Attach the report. For a long document, give the agent the section names you want it to inspect.

```prompt
Read the executive summary and the results section. Find claims in the summary that the results don’t support. Give a page reference for each finding and suggest a more precise sentence.
```

## Build a browser extension

Open a regular web page with a tool-capable agent and **Tools → Browser** enabled. Stay on that tab as the agent builds and tests the preview. If you already have a result worth keeping, **Extensions → Make this an extension** prepares an editable prompt.

```prompt
Build a Ternlet extension that groups my open tabs by website. Let me filter by title. Request only the tab list. Test the filter with fictional examples and leave the panel in preview so I can review its access.
```

For a panel that follows one website, [build a reading list](extensions/build).

## Design a dashboard

Open the built-in Canvas editor before starting this task.

```prompt
Design a start page with my favorite links, a searchable list of open tabs and a small agent activity summary. Use sample data for the preview. Propose the layout and explain what each live connection would access. Let me review the proposal before installation.
```

> **Tip** A prompt helps communicate your intent. Use [tool and permission controls](agents/permissions) to set actual access limits.
