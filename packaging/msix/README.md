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

## Browser extension (native messaging): what breaks in MSIX

The extension talks to the program through native messaging. On Windows, the browser finds the program by reading a registry key under `HKCU\Software\…\NativeMessagingHosts\app.downloadfast.host`, which points to a JSON manifest file, which gives the path of the program to start. Inside an MSIX package, each of those three steps fails:

1. **Registry.** A packaged app's writes to `HKCU` are redirected into a private registry hive for the package. Only the app sees them, so Chrome, Edge and Firefox wouldn't find the host. Turning this off needs the restricted `unvirtualizedResources` capability. The per-key version (flexible virtualization) needs Windows 11, which is above the 1809 minimum. Microsoft reviews that capability, and it still means writing outside the package.
2. **Manifest file.** `setup-browser` wrote the JSON to `%APPDATA%\downloadfast\native`. New files that a packaged app writes in AppData are also redirected to a per-package location (Windows 10 1903 and later), so the path in the registry wouldn't exist for the browser.
3. **Program path.** The path would be the package's folder under `C:\Program Files\WindowsApps\…`. That folder name changes with every Store update. A program started there directly by the browser also runs outside the package, so it sees the real AppData, not the app's, and couldn't find the running Download Fast.

The registry keys that asked Chrome, Brave and Edge to install the extension from their stores (`…\Extensions\<id>`) are redirected the same way.

So on this branch the extension can't reach the program. The native messaging host code (`crates/app/src/host.rs`) is still there, so whichever option below is chosen can reuse it.

### Store-safe options (not built yet)

- **A. A `downloadfast:` link type, declared in this manifest (recommended to start with).** Add a `windows.protocol` extension to `AppxManifest.xml`. The extension then opens `downloadfast:add?url=…` instead of calling native messaging. Windows hands the link to the packaged app, so nothing is written outside the package, and it works on 1809. Costs: the browser asks "Open Download Fast?" the first time (the user can tick "always allow"). Links only go one way, so the extension can't show whether the program is running.
- **B. A local connection from the extension to the program.** The program already listens on `127.0.0.1` for its own command line. The extension could connect to it after a one-time pairing code shown in Settings. This allows two-way status. It needs a new version of the extension in the Chrome, Edge and Firefox stores and more work.
- **C. Keep native messaging with `unvirtualizedResources`.** This is the closest to today's behaviour. But it needs the restricted capability with a written justification, and the Store may refuse it. It still writes outside the package, and it doesn't fix problem 3.
