{"title":"Try the WebMCP Playground","summary":"Filter a sample catalog and inspect a form using the built-in Nordic Audio Studio page.","keywords":["fixture","test page","Nordic Audio Studio","shopping cart","sample catalog","filter_products","search_support_tickets","declarative forms"],"related":["webmcp","webmcp/page-tools","agents/reviews","troubleshooting/websites"]}

The Playground is a bundled practice site with a fictional catalog and support tickets. You can try it without an agent. Open `ternlet://playground` or find **Open Built-in WebMCP Test Fixture** in `Ctrl+K`.

[Open the Playground](action:playground)

![The Playground catalog with Page tools showing the add_to_cart arguments in the right drawer](assets/tools.png)

## Find one product

1. In the Playground tab, press `Ctrl+Shift+I` and select `filter_products`.
2. Under **Form**, set `category` to `headphones` and `maxPrice` to `400`. If using **JSON**, enter `{"category":"headphones","maxPrice":400}`.
3. Choose **Run**. The catalog should show one match, **Oslo Wireless ANC** at $329. Look for the same result under the tool and a new line in **Page Event Log**.

## Find the matching form

Select `search_support_tickets` and choose **Highlight**. Look for the corresponding form on the page. Run a query for `Bluetooth` with high priority and open tickets only. Look for ticket `TK-101`.

## Try it with an agent

In the same tab, press `Ctrl+I`, choose a tool-capable agent and send this prompt.

```prompt
Use filter_products to list headphones under $400. Report the product name, price and stock status. Leave the shopping cart unchanged.
```

Compare the answer with your manual result. If the tool is missing, [check the site’s registrations](troubleshooting/websites).

> **Tip** Bookmark `ternlet://playground` to reopen this practice page after restarting Ternlet.
