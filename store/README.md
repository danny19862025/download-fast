# Publishing the extension to the browser stores

Once the extension is in the Chrome Web Store and Edge Add-ons, installing Download Fast asks Chrome and Edge to add it. This is how IDM and other download managers do it. The next time the browser starts, it shows **"New extension added"** and you click **Enable** once. The browsers always ask for that click.

Everything to upload is ready:

| What | Where |
|---|---|
| Extension for the Chrome Web Store | `extension/dist/store/downloadfast-chrome-web-store-0.1.0.zip` |
| Extension for Edge Add-ons | `extension/dist/store/downloadfast-edge-addons-0.1.0.zip` |
| Extension for Firefox Add-ons (optional) | `extension/dist/store/downloadfast-firefox-addons-0.1.0.zip` |
| Text for every box | [LISTING.md](LISTING.md) |
| Privacy policy | [PRIVACY.md](PRIVACY.md) |
| Icon, logo, screenshots, promo tiles | `images/` |

`node extension/build.js` (also run by `packaging\windows\build.ps1`) rebuilds the zips.

## 1. Before you start: two public web pages

The stores ask for both, and the reviewers use the first one to test the extension.

1. **A download page for the Download Fast installer**, so reviewers and users can get the program. A free GitHub repository with a *Release* that has `DownloadFast-0.1.0-setup.exe` attached works well.
2. **A page with the privacy policy.** Put the text of PRIVACY.md on a public page, for example a file in the same GitHub repository or a GitHub Gist. Fill in your contact first.

Then put the download page's address in place of `<YOUR DOWNLOAD PAGE>` in the description and the reviewer notes in LISTING.md.

## 2. Chrome Web Store ($5, once)

1. Go to the Chrome Web Store Developer Dashboard (chrome.google.com/webstore/devconsole), sign in with a Google account, pay the one-time $5 registration fee and verify your email.
2. Click **New item** and upload `downloadfast-chrome-web-store-0.1.0.zip`.
3. **Store listing** tab: the description, category, language, the 128×128 icon, the screenshots and the small promo tile (the marquee is optional). Text is in LISTING.md.
4. **Privacy** tab: the single purpose, the permission justifications, "No" for remote code, the data usage answers and the privacy policy address. All in LISTING.md.
5. **Distribution** tab: Public, all regions.
6. **Test instructions** (if offered): the reviewer notes from LISTING.md.
7. Click **Submit for review**. Reviews usually take a few days, sometimes longer for a first item.
8. The item's **ID** (32 letters, a–p) is at the top of the item page and in its address. Send it to me.

## 3. Microsoft Edge Add-ons (free)

1. Go to Microsoft Partner Center (partner.microsoft.com/dashboard/microsoftedge), sign in with a Microsoft account and register as an Edge developer (free).
2. **Create new extension** and upload `downloadfast-edge-addons-0.1.0.zip`.
3. **Availability**: Public, all markets.
4. **Properties**: category Productivity, the privacy policy address, and the download page as the website.
5. **Store listings** → English: the description, the 300×300 logo, the screenshots and promo tiles, the search terms.
6. **Submit**, with the reviewer notes in *Notes for certification*. Reviews take up to about a week.
7. The **Extension ID** is on the extension's *Overview* page once it is published. Send it to me.

## 4. Firefox Add-ons (optional, free)

Firefox doesn't let a program request an extension the way Chrome and Edge do, so this only gives Firefox users a proper store page to install from. Sign in at addons.mozilla.org/developers, choose *Submit a New Add-on*, "On this site", upload `downloadfast-firefox-addons-0.1.0.zip`, and use the same text. Its ID stays `downloadfast@downloadfast.app`, so nothing changes in the program.

## 5. What I do with the IDs

They go into two lines in `crates/app/src/host.rs`:

```rust
pub const CHROME_STORE_ID: &str = "<Chrome Web Store ID>";
pub const EDGE_STORE_ID: &str = "<Edge Add-ons ID>";
```

From then on, the installer (through `downloadfast setup-browser`):
- asks Chrome and Brave to add the extension from the Chrome Web Store, and Edge from Edge Add-ons (a registry entry under `HKCU\Software\<browser>\Extensions\<ID>`);
- lets the store copies talk to the program, as well as the hand-loaded copy;
- removes those entries again when Download Fast is uninstalled.

Then I rebuild the installer, and every new install connects the browsers by itself, apart from the one **Enable** click.

## Updating the extension later

Raise `version` in both `extension/manifest.chrome.json` and `extension/manifest.firefox.json`, run `node extension/build.js`, and upload the new zips as a new version of each item. Browsers update the extension by themselves.
