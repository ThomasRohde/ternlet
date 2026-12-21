{"title":"Create a live HTML preview","summary":"Ask for a self-contained dashboard, watch it update and save a copy for later.","keywords":["generated files","artifact","HTML","dashboard","live preview","original chat","Save as","output","report"],"related":["browser/local-files","agents/documents","agents/folders","privacy/storage"]}

Use a regular tab with an agent that supports tools. Open **Tools** beside the message box and leave **Generated files** enabled. Ternlet provides a separate output folder for this conversation, so you can try this without sharing a project.

## Create the first version

```prompt
Create a self-contained file called journeys.html. Show three ferry crossings with 84, 121 and 97 passengers, the total and the busiest crossing. Put a small chart beside a table. Keep all styles in the file and use no external resources. Show me the generated file.
```

Check the result card. Review unfamiliar HTML before opening it because a page can run scripts and make network requests. Choose **Open** to view the result in Ternlet. The passenger total should be 302.

## Watch a change

1. Select the file icon beside the address and turn on **Reload when file changes**.
2. Choose **Original chat** in the preview. If the agent needs to see the layout, use **Share preview with** and check the named agent.
3. Send this follow-up, then return to the preview.

```prompt
Update the existing journeys.html. Add a capacity of 150 people per crossing and show the percentage occupied beside each count. Keep the table, chart and total.
```

The preview reloads after the file changes. A reload ends a live document share. Grant another visual check if you need one.

## Keep a copy

Use **Save as** on the latest card to save one file under a new name. For a page that uses other files, choose **Show in Explorer** and copy the whole folder. Removing a conversation leaves its generated files on disk.
