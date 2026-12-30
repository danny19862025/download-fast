# Store listing text

Copy each part into the matching box. The same text works for the Chrome Web Store, Microsoft Edge Add-ons and Firefox Add-ons.

## Name

Download Fast

## Summary (short description, 132 characters at most)

Send links and downloads to the Download Fast download manager.

(This is also the `description` in the extension's manifest, so the Chrome Web Store fills it in by itself.)

## Description

> Edge asks for at least 250 characters; this is about 1,500.

```
Download Fast is a free download manager for Windows (a Linux version is coming). This extension connects your browser to it.

Important: the extension needs the Download Fast program, installed on the same computer. Get it at https://github.com/danny19862025/download-fast/releases/latest.

What it does
• Downloads you start in the browser go to Download Fast instead. You can turn this off, or set a minimum size so small files stay in the browser.
• Right-click any link, video or audio and choose "Save with Download Fast".
• The toolbar button opens the Download Fast window.

Why use Download Fast
• Faster: each file is fetched over several connections at once (8 by default, up to 32).
• Steadier: pause and resume at any time, even after a restart. Broken downloads can be retried, and a broken mirror is skipped.
• Tidy: files can be sorted into Video, Music, Archives, Documents, Programs and Images folders.
• In control: a download queue, a speed limit, and a daily time window (for example, only at night).
• Polite to servers: it respects "slow down" answers from servers and never opens more than 8 connections to one server.

Good to know
• Downloads from private windows, and from sites you list in the extension's options, stay in the browser.
• If Download Fast can't take a download, it goes back to the browser, so nothing is lost.
• Download Fast doesn't use your browser's cookies, so files behind a sign-in may fail. Add those sites to the list in the options.
• Only ordinary web downloads (http and https). No DRM-protected or streaming video.

Privacy
The extension sends nothing to us or to anyone else. It passes the link of a download to the Download Fast program on your own computer, which then downloads the file directly from the website. No tracking, no ads, no accounts.
```

## Links

- Homepage / website: https://danny19862025.github.io/download-fast/
- Download page: https://github.com/danny19862025/download-fast/releases/latest
- Privacy policy: https://github.com/danny19862025/download-fast/blob/main/PRIVACY.md

## Category

- Chrome Web Store: **Tools**
- Edge Add-ons: **Productivity**
- Firefox Add-ons: **Download Management**

## Language

English

## Search terms (Edge: up to 7)

download manager, downloader, accelerator, resume downloads, segmented download, download queue, speed limit

## Single purpose (Chrome Web Store, Privacy tab)

```
Hand downloads and links from the browser to the Download Fast download manager installed on the same computer.
```

## Permission justifications (Chrome Web Store, Privacy tab)

| Permission | Justification to paste |
|---|---|
| `downloads` | Notices when the user starts a download, so it can be handed to the Download Fast program instead (the user can turn this off). If the program can't take it, the download is given back to the browser. |
| `nativeMessaging` | Talks to the Download Fast program installed on the same computer, which does the actual downloading. This is the only place links are sent. |
| `contextMenus` | Adds "Save with Download Fast" to the right-click menu of links, video and audio. |
| `notifications` | Tells the user that a download was sent to Download Fast, or why it couldn't be. |
| `storage` | Keeps the extension's own settings (takeover on or off, minimum size, sites to skip) in the browser. |

Host permissions: none. Remote code: **No, I am not using remote code.**

## Data usage (Chrome Web Store, Privacy tab)

The extension doesn't send data anywhere off the computer. Download links go only to the Download Fast program on the same machine, through the browser's native messaging. So the honest answer is to tick **none** of the data types.

If a reviewer asks anyway, the closest type is **Web history** (the address of a file being downloaded). Then tick it, and tick the three statements:

- I do not sell or transfer user data to third parties, outside of the approved use cases.
- I do not use or transfer user data for purposes that are unrelated to my item's single purpose.
- I do not use or transfer user data to determine creditworthiness or for lending purposes.

## Notes for the reviewers (Edge "Notes for certification", Chrome "Test instructions", Firefox "Notes to reviewer")

```
This extension works together with the Download Fast desktop program (Windows), which reviewers need to install to test it:
1. Download and run the installer from https://github.com/danny19862025/download-fast/releases/latest. It needs no administrator rights and registers the native messaging host app.downloadfast.host for this extension.
2. Restart the browser.
3. Start any download (for example a .zip from any site): it is cancelled in the browser and appears in the Download Fast window. Or right-click a link and choose "Save with Download Fast".
4. The toolbar button opens the Download Fast window.
Without the program installed, the extension cannot do anything; downloads then stay in the browser as normal.
```

## Images (in `images/`)

| File | Chrome Web Store | Edge Add-ons |
|---|---|---|
| `icon-128x128.png` | Store icon (required) | – |
| `icon-300x300.png` | – | Extension Store logo (required) |
| `screenshot-1-1280x800.png`, `screenshot-2-1280x800.png` | Screenshots (at least 1 required) | Screenshots (optional) |
| `promo-small-440x280.png` | Small promo tile (required) | Small promotional tile (optional) |
| `promo-marquee-1400x560.png` | Marquee promo tile (optional) | Large promotional tile (optional) |

Firefox Add-ons takes the icon from the extension itself; screenshots are optional there.



