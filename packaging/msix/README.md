# Download Fast for the Microsoft Store (MSIX)

This is the `microsoft-store` branch. It builds an unsigned MSIX package for Partner Center. The Store signs it on submission and delivers updates, so this build never checks for, downloads or installs updates itself.

## Before the first submission

1. In Partner Center, open the app, then **Product management → Product identity**.
2. Paste the three values into `AppxManifest.xml` (they are marked `TODO`):
   - `Package/Identity/Name` → `<Identity Name="…">`
   - `Package/Identity/Publisher` → `<Identity Publisher="CN=…">`
   - `Package/Properties/PublisherDisplayName` → `<PublisherDisplayName>…</PublisherDisplayName>`

`build.ps1` refuses to make a package while any of them still says TODO.

## Build

From a Developer PowerShell for Visual Studio (or after `vcvars64.bat`), with the Windows SDK installed:

```powershell
powershell -ExecutionPolicy Bypass -File packaging\msix\build.ps1
```

Output: `dist\DownloadFast-<version>-x64.msix`. The package version is the `Cargo.toml` version plus `.0`. To try the build script before the identity values are in, add `-AllowPlaceholders` (Partner Center rejects that package).

To redraw the logo assets (`Assets\`) after changing `packaging\downloadfast.svg`, run `packaging\msix\make-assets.ps1`.

## What the package contains

- `downloadfastw.exe`: the window (Start menu entry), as a full-trust desktop app (`runFullTrust`), x64, Windows 10 1809 (10.0.17763) or later.
- `downloadfast.exe`: the command line, reachable as `downloadfast` in any terminal through an app execution alias. The alias replaces the old installer's PATH change, which the Store doesn't allow.
- The logo assets and the licence.

## What this branch removes, and why

| Removed | Why |
|---|---|
| About → Check for updates, Download and install, and the GitHub release check behind them | The Store delivers updates. A Store app must not download or install itself. |
| `downloadfast setup-browser` | It wrote browser registry keys and files outside the package (see below). |
| Settings → Set up Chrome / Set up Edge, and the guide that loaded the unpacked extension from the install folder | It depended on that registration and on developer-mode extensions. |
| `packaging/windows` Inno Setup installer and its build script | The Store ships MSIX. The installer also changed PATH and ran `setup-browser`. |

About now shows only the name, version, MIT licence, the privacy policy and the issues page.

## Opening at sign-in

The installer version adds itself to the per-user Run key. A Store app can't, so the package
declares a start-up task instead (`windows.startupTask`, TaskId `DownloadFastAtSignIn`, matching
`TASK_ID` in `crates/app/src/autostart.rs`). It is on by default: Windows turns it on the first
time Download Fast runs. Settings > *Open Download Fast when I sign in* switches it through the
`StartupTask` API, and the person can also turn it off in Windows Settings > Apps > Startup;
Windows then keeps it off until they turn it back on there. When Windows starts the app this way
(`ActivationKind::StartupTask`), the window opens minimized.

## Browser extension (native messaging): what breaks in MSIX

The extension talks to the program through native messaging. On Windows, the browser finds the program by reading a registry key under `HKCU\Software\…\NativeMessagingHosts\app.downloadfast.host`, which points to a JSON manifest file, which gives the path of the program to start. Inside an MSIX package, each of those three steps fails:

1. **Registry.** A packaged app's writes to `HKCU` are redirected into a private registry hive for the package. Only the app sees them, so Chrome, Edge and Firefox wouldn't find the host. Turning this off needs the restricted `unvirtualizedResources` capability. The per-key version (flexible virtualization) needs Windows 11, which is above the 1809 minimum. Microsoft reviews that capability, and it still means writing outside the package.
2. **Manifest file.** `setup-browser` wrote the JSON to `%APPDATA%\downloadfast\native`. New files that a packaged app writes in AppData are also redirected to a per-package location (Windows 10 1903 and later), so the path in the registry wouldn't exist for the browser.
3. **Program path.** The path would be the package's folder under `C:\Program Files\WindowsApps\…`. That folder name changes with every Store update. A program started there directly by the browser also runs outside the package, so it sees the real AppData, not the app's, and couldn't find the running Download Fast.

The registry keys that asked Chrome, Brave and Edge to install the extension from their stores (`…\Extensions\<id>`) are redirected the same way.

So native messaging can't work from the package. Instead the Store build uses a local connection (option B below).

### What the Store build does: a local connection (option B)

While Download Fast is open (window or `downloadfast daemon`), it also listens on `127.0.0.1:47873` (`crates/app/src/bridge.rs`). The extension (version 0.1.1 or later) tries native messaging first and, when that isn't there, sends the same messages to that port (`BRIDGE_URL` in `extension/src/logic.js`). Only `ping`, `add` and `show` are accepted.

Who may use it:
- Only connections to 127.0.0.1, and only with `Host: 127.0.0.1:47873` or `localhost:47873`. This stops DNS-rebinding tricks.
- Only requests whose `Origin` is the Download Fast extension: the Chrome Web Store, Edge Add-ons or unpacked Chrome ID, or a Firefox extension. Web pages can't set `Origin`, so a website can't add downloads. Firefox gives each install a random `moz-extension://` origin, so any Firefox extension passes. Extensions can already download files themselves, so this adds no new power.
- The extension uses CORS, so it needs no new browser permission.

Limits:
- Download Fast has to be open. When it isn't, the extension hands the download back to the browser, as before.
- If another program already uses port 47873, the bridge doesn't start and Download Fast says so on stderr.

### Other options considered

- **A. A `downloadfast:` link type, declared in this manifest.** Windows would hand `downloadfast:add?url=…` to the packaged app. The browser asks "Open Download Fast?" first, and links only go one way. It could still be added later to start Download Fast when it isn't open.
- **C. Keep native messaging with `unvirtualizedResources`.** This needs a restricted capability the Store may refuse, it still writes outside the package, and it doesn't fix problem 3.
