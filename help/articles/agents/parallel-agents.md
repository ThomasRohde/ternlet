{"title":"Run agents in parallel","summary":"Start independent tasks in two tabs, review requests and keep browsing while the agents work.","keywords":["multitasking","queue","simultaneous","waiting","background","parallel","Ctrl+Shift+K","stop all","multiple agents","work","run two tasks","concurrent","parallel agents"],"related":["agents/conversations","agents/tab-context","agents/reviews","troubleshooting/agents"]}

Planning a day trip? Give the timetable and the museum their own tabs. Each tab keeps its own conversation, even if you choose the same provider twice.

## Try two tasks

1. Open a train timetable. Press `Ctrl+I`, choose an agent and send the first prompt.

```prompt
Find two Saturday departures that arrive before noon. Include the arrival time and any changes. Use this page only and leave all bookings untouched.
```

2. Open the museum website in another regular tab. Start a second conversation with this prompt.

```prompt
Check Saturday opening hours and the last admission time. Flag any holiday exceptions. Give me the source for each answer.
```

3. Continue browsing in a third tab. Click **Agents** or press `Ctrl+Shift+K` to check both tasks.
4. Use the arrow keys to select a row and `Enter` to visit its tab. Choose **Review** when a request needs a decision. Check the actual target on the card.

[Open Agents](action:agents)

Most page tasks can continue in the background. When an agent is [building or testing an extension](extensions/build), keep its original tab selected so it can work with the preview.

## Read the queue

Requests appear first. The toolbar count covers agents connecting or working. A queued task waits for a slot. A task waiting for approval normally frees its slot and may rejoin the queue after you answer.

Set the number of simultaneous tasks under **Settings → Parallel Agents**. The default is three and you can choose from one to eight. Your provider may also have usage limits.

## Stop a task

Use the square stop button on its row. **Stop all agents** asks for confirmation before canceling embedded work, including queued prompts. Your drafts and conversations remain available.

> **Warning** Stopping a task cannot reverse actions the page has already completed. Check the page before you retry.
