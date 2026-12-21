# Verify Ask Ternlet without a live account

Run these commands from the repository root in PowerShell with Node 24 or newer.

```
cargo build --locked --bin ternlet
.\tests\help\ask-preview.ps1
```

For a release build, pass `-Executable .\target\release\ternlet.exe`. The script starts a local Chat Completions fixture, copies the executable to a fresh folder under `target\help-preview` and opens it with an isolated profile. WebView2 uses local resources. Leave the selected Direct API provider on `fixture`. Close the preview window to stop the fixture and print its counters. The script leaves the test folder for inspection.

1. Read and search Help before submitting a question. The printed control address should show `started = 0`.
2. Open **Ask Ternlet**. Check the recipient, then ask **How do I review permissions?** The fixture calls the installed handbook's search and read tools. Open the citation to verify the article. The counters `searched` and `read` should both advance.
3. Submit **fixture fail**. Expect a recoverable provider error. Offline search and article navigation should still work.
4. Submit **fixture wait**, then press **Stop**. Check that `waiting` returns to zero and `closed` advances. Ask another question. A stopped answer must never appear in the new request.
5. Try a pending question again. Close the tab or navigate away. The pending request should close. Check that other tabs and drafts remain intact.
6. Confirm `rejected = 0`. The fixture rejects extra tools, earlier user turns, browser context and the unrelated test tab marker. It retains counters only.

For scripted desktop tests start `node tests/help/ask-provider.mjs <fresh-directory> --profile`. Read `ready.json` for `baseUrl`, `model`, `apiKey` and `control`. Omit `--profile` to provide your own **disposable** profile. GET `/state` and POST `/shutdown` on the control address. The fixture accepts loopback connections only. Successful responses are scripted and exercise the real application tool loop.

Run `node --test tests/help/ask-provider.test.mjs` to check the fixture itself. Run `cargo test --locked -p mcp-hub -p agent-host` for the embedded-channel tests and the controlled Direct API and ACP provider tests. A real external provider may have independent access to files, commands or other services. These tests use no real provider.
