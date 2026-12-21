{"title":"Manage extensions and access","summary":"Fix a panel, restore a previous version, revoke permissions or move a design to another profile.","keywords":["Manage extension","edit with agent","ask agent to repair","extension data","restore version","roll back","disable","revoke","remove","update extension","duplicate","import","export","package","JSON","Stop trusting","Turn off auto-load","Turn on auto-load"],"related":["extensions","extensions/build","privacy/storage","canvas/install"]}

On a regular web page, open the plug icon and choose **Manage** beside an extension. In an open panel, the ellipsis opens **Manage extension**. Check whether you’re looking at the draft or the installed version.

## Edit or repair a panel

Choose **Edit with agent** to let this conversation work with the extension’s source. If a site layout changed and a field disappeared, try **Ask agent to repair** when offered. Check the prepared request and send it from the affected page.

Test the revised preview. Its temporary storage starts separately from your saved data. Choose **Review → Update** to replace the installation. To go back, find **Version history**, choose **Roll back…**, review access and select **Restore version**. Restoring changes the code and keeps the current data.

## Pause or revoke access

- **Disable** stops the panel and hides its shortcuts. **Enable** brings it back with its existing grant.
- **Revoke access** removes the grant. To reconnect, check the installed version under **Review access** and choose **Allow access**.

While connected, a panel can run a native website read automatically for the exact inputs you reviewed. Changes still need your approval. Check any addresses or proposed messages on the review screen. You decide whether to send a draft.

## Control trusted reads

In **Manage extension**, find **Trusted reads** to see which saved scripts you approved. The [shield](agents/permissions) sets the current tab’s level. **Do not trust** pauses automatic reads, **Balanced** uses your saved approvals and **YOLO** can run other eligible tools until the chat, page or tools change.

- **Turn off auto-load** keeps the approval and stops Ternlet from running the named button when the extension opens. Choose **Turn on auto-load** to start again.
- **Stop trusting** turns off auto-load and brings back prompts for those scripts. It leaves the extension installed and your default site view unchanged.

To stop a reader from contacting publishers, close it or [revoke its access](extensions/manage#pause-or-revoke-access). **Stop trusting** only changes saved script approvals. [Reading linked articles](extensions#read-the-main-article) is part of the reader’s installation review.

If **Trust reads…** is missing, check that you’ve kept the extension and opened the matching site. It appears for eligible saved read scripts, including reads with numeric story IDs and page numbers. Free text and changes need separate review. **Trust & auto-load** also needs a [load button](extensions#load-stories-automatically) that asks for a read without inputs.

Trust belongs to this profile, site, installed version and reviewed scripts. A draft can’t use it. Changing a script requires a new review. Disabling, revoking, updating, rolling back or removing the installation clears trust.

## Change the default site view

Choose **Stop opening automatically** under **Manage** to keep the extension available on demand. To switch to a different extension, open it in [Full page](extensions#fill-the-tab-with-a-site-extension) and choose **Use by default**. Only one default applies to each approved site and path. The most specific matching path wins.

This choice belongs to the current profile and installed version. Editing a draft leaves it in place. Disabling, revoking, removing, updating or rolling back clears it. After enabling or reviewing another version, choose the default again.

## Move a design or remove it

**Source → Export JSON** saves the design. **Import** and **Duplicate** each make a new draft without grants or saved data. Check unfamiliar source before allowing access.

**Remove → Remove, keep data** deletes the source, versions and permissions. Use **Manage data** on the retained entry to save a private copy or erase it. **Erase everything** removes the extension and its data.

> **Privacy** Anything written into the source travels with the design. **Save private data…** creates a separate JSON file for your records. Keep it private.
