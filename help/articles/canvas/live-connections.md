{"title":"Connect a canvas to live data","summary":"Review the data a design requests, enable specific actions and withdraw access when you’re done.","keywords":["connections","grant","browser data","Allow these actions","tabs","favorites","agent activity","live feed","read only","revoke"],"related":["canvas/install","canvas/examples","agents/permissions","troubleshooting/canvas"]}

A design can ask to display open tabs, favorites, agent activity, settings or results from a website’s tools. Start in the built-in editor at `ternlet://canvas`. A saved design can describe a connection before you grant access.

## Connect a read-only dashboard

1. Open a design such as **Mission Control**. Choose **Review access** or open **Connections**.
2. Read **Requested** to see the sources. Check the available actions separately. Leave **Allow these actions** off for a read-only page.
3. Choose **Connect**. Return to the visible dashboard after opening or closing a regular tab. It can take a few seconds for the view to refresh.

For actions such as pinning a tab, return to **Review access**, check the list, enable **Allow these actions** and choose **Save access**. Changed requests can need a new review.

## Connect a website

Choose the intended regular tab and check the site, tool and arguments before each read or action. A website change can require separate approval at the target site under **Agent permissions → Manage permissions… → Access → Built-in Canvas**. Trusting an embedded agent does not authorize a canvas.

## Know what stays private

Private tabs stay out of these feeds. Agent activity can show status and tool counts without conversation text. Exported JSON and HTML exclude live browser rows and website responses.

> **Privacy** Printing a visible page or taking a screenshot can include the live results you see.

## Disconnect

Choose **Connections → Revoke access**. Matching installed copies share this document’s grant in the profile. You can also manage grants through **Ctrl+K → Manage Canvas apps and connections**. Removing a placement and revoking a grant are separate choices.
