# HN · Story Reader

## Try the Windows preview

1. Run **Try HN Reader.cmd**. Always use this launcher so the preview stores its profile next to the executable. It opens Hacker News in an isolated copy of Ternlet. The reader starts as a draft with no approvals.
2. On Hacker News, choose **Extensions → Preview** beside **HN · Story Reader**. The first story is sample data. Choose **Review**, check the linked article access and the two saved scripts, then **Keep extension**.
3. Choose **Full page → Load stories**. For a single approval choose **Allow once**. For automatic loading on future visits, inspect **Trust reads… → Show scripts** and choose **Trust & auto-load** if you trust both scripts. You can stay on **Balanced**. **Use by default** also opens the reader when you return to the site.
4. Select a headline. The reader contacts its publisher directly without browser cookies. **Discussion** opens HN comments. **Open original** asks before opening a normal tab. Use it for paywalls, interactive sites, PDFs and other unsupported formats. **Show original** returns to the underlying HN page.

## Reading

Use **Focus** for a single column. In the side panel, use **‹ Feed** to return to the list. Adjust text size with **A−** and **A+** or select the sun or moon to switch themes. Only display preferences are saved by the extension. The story cache and scroll positions last until you reload the feed or change the connected page.

With focus inside the reader, **J** and **K** step through headlines. **S** and **D** switch views. **F** toggles focus mode in a wide window. **/** focuses the filter. Select **Load stories** again to refresh the list from the underlying page.

## Build or import

Run `python examples/extensions/hn-reader/build.py target/hn-reader` from the repository root with a new output directory. Add `--browser target/debug/ternlet.exe` to prepare a standalone preview after building this branch on Windows. The separate preview uses the two included site scripts. No profile, approvals or browsing data are copied.

With a build that supports `articleLinks`, use **Extensions → Import** on Hacker News to import **HN-Reader.json** into a profile that already has compatible saved `list_stories` and `get_item` scripts. The JSON references these scripts by name. It does not contain their code or grant permission. The stock 1.26.3 release lacks this capability.

For the desktop test, run `python -B tests/extensions/articles.py unique-name` after a debug build. Add `--publisher` to exercise live extraction from the public article used in the regression case.
