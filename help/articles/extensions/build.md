{"title":"Build a reading list extension","summary":"Ask an agent to make a site panel, test it with sample headings and decide when it can read a live page.","keywords":["create extension","build a side panel","make this an extension","preview","disconnected","Try with access","Keep extension","permissions","reading list","install extension"],"related":["extensions","extensions/manage","agents/setup","agents/permissions"]}

Pick two public articles on the same HTTPS site, each with a visible main heading. Start on the first article. Choose a [tool-capable agent](agents/setup) and check that **Tools → Browser** is on.

## Describe the panel

Open **Extensions → Create extension**. Finish the prepared sentence with the following text. Check the entire draft, including any earlier text in the message box, before sending it.

```prompt
a reading list for this site. Show the current article heading and let me save it locally, skip duplicates and remove one heading at a time. Request only the visible heading and local storage. Test with two fictional headings and leave the panel in preview.
```

Keep the original tab selected while the agent builds and tests. The agent can inspect this page to design the panel. The disconnected preview itself uses sample data and temporary storage.

## Verify the draft

Try saving the same sample twice. You should see a single entry. Remove it and check the empty list. Ask for changes in the same conversation if the controls behave differently.

Choose **Full page** to check the layout at the width of the tab. You can also ask the agent to move the selected site extension for this visit.

```prompt
Show this same extension across the whole page. Keep the current selection and leave my default unchanged.
```

Use **Side panel** to return to the smaller layout. **Use full panel** only hides the conversation in the side panel.

## Try it on your page

1. Choose **Review** in the preview header. Check the site, page field and storage request. This example only needs the visible heading and storage. If you see website tools or other access you didn’t expect, ask for a narrower draft.
2. Choose **Try with access**. In **Connected preview**, check that the real heading appears. Save it.
3. Choose **Review** again, then **Keep extension**. Check that the saved heading came across from this first connected trial.
4. Open the second article and save its heading. Reopen the panel from **Extensions** to confirm both entries remain.

Closing a trial ends its temporary access. For future changes, use [Edit with agent](extensions/manage) to revise your installation.

For a news reader, ask the agent to use Ternlet’s [linked article reader](extensions#read-the-main-article) for the visible headline links. Ask it to load an article only when you select a story and include **Open original** for pages that need the full website. Review **Read linked public articles** before connecting.

A reader that uses saved scripts can offer [trusted reads](extensions#load-stories-automatically) after installation. To make automatic loading available, ask the agent for a dedicated **Load stories** button that reads the feed without inputs. You choose whether to trust the scripts yourself.
