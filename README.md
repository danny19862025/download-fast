<div align="center">

# Download Fast

### 🌐 **[Visit the Official Website → danny19862025.github.io/download-fast](https://danny19862025.github.io/download-fast/)**

A fast, polite, open-source download manager for **Windows** and **Linux**, written in **Rust** with a native **Slint** interface, full **CLI**, and official browser extensions for **Mozilla Firefox** and **Microsoft Edge**.

[![Website](https://img.shields.io/badge/Website-Live%20Showcase-14b8a6?style=for-the-badge&logo=githubpages&logoColor=white)](https://danny19862025.github.io/download-fast/)
[![Release](https://img.shields.io/badge/Version-v0.1.1-0f766e?style=for-the-badge&logo=github&logoColor=white)](https://github.com/danny19862025/download-fast/releases/latest)
[![Firefox Add-on](https://img.shields.io/badge/Mozilla%20Firefox-Add--on-ff7139?style=for-the-badge&logo=firefox&logoColor=white)](https://addons.mozilla.org/en-US/firefox/addon/download-fast/)
[![Edge Add-on](https://img.shields.io/badge/Microsoft%20Edge-Add--on-0078d7?style=for-the-badge&logo=microsoftedge&logoColor=white)](https://microsoftedge.microsoft.com/addons/detail/iaonjdfdcghggijldhoilheddddbannh)
[![Chrome Web Store](https://img.shields.io/badge/Google%20Chrome-Web%20Store-4285f4?style=for-the-badge&logo=googlechrome&logoColor=white)](https://chromewebstore.google.com/detail/download-fast/kimnhmehlpgdocpbdjpplgphbicfmbfo)
[![Microsoft Store](https://img.shields.io/badge/Microsoft%20Store-Get%20it-0067b8?style=for-the-badge&logo=microsoftstore&logoColor=white)](https://apps.microsoft.com/detail/9N9SD5556HLB)
[![License: MIT](https://img.shields.io/badge/License-MIT-334155?style=for-the-badge)](LICENSE)

<p>
  <a href="https://danny19862025.github.io/download-fast/"><strong>🌐 Website</strong></a>
  &nbsp;&middot;&nbsp;
  <a href="https://github.com/danny19862025/download-fast/releases/latest"><strong>⬇️ Releases</strong></a>
  &nbsp;&middot;&nbsp;
  <a href="https://apps.microsoft.com/detail/9N9SD5556HLB"><strong>🛍️ Microsoft Store</strong></a>
  &nbsp;&middot;&nbsp;
  <a href="#browser-extensions"><strong>🧩 Edge &amp; Firefox Extensions</strong></a>
  &nbsp;&middot;&nbsp;
  <a href="#windows-installation-windows-10--11"><strong>🪟 Windows Install</strong></a>
  &nbsp;&middot;&nbsp;
  <a href="#linux-installation--dependencies"><strong>🐧 Linux Install (All Distros)</strong></a>
  &nbsp;&middot;&nbsp;
  <a href="#command-line-interface"><strong>💻 CLI</strong></a>
  &nbsp;&middot;&nbsp;
  <a href="PRIVACY.md"><strong>🔒 Privacy</strong></a>
</p>

![Download Fast Window](docs/screenshot.png)

</div>

---

## Table of Contents

- [What Download Fast Does](#what-download-fast-does)
- [Browser Extensions (Firefox, Edge, Chrome & Brave)](#browser-extensions)
- [Windows Installation (Windows 10 & 11)](#windows-installation-windows-10--11)
- [Linux Installation & Dependencies (All Distros)](#linux-installation--dependencies)
  - [Linux Dependencies Matrix](#linux-dependencies-matrix)
  - [Debian / Ubuntu / Linux Mint / Pop!_OS / Elementary OS](#debian--ubuntu--linux-mint--pop_os--elementary-os)
  - [Fedora / Nobara / RHEL / Rocky / AlmaLinux](#fedora--nobara--rhel--rocky--almalinux)
  - [Arch Linux / EndeavourOS / CachyOS / Manjaro / Garuda](#arch-linux--endeavouros--cachyos--manjaro--garuda)
  - [openSUSE (Tumbleweed & Leap)](#opensuse-tumbleweed--leap)
  - [Alpine Linux](#alpine-linux)
  - [Void Linux](#void-linux)
  - [Universal Linux AppImage (Any Distro)](#universal-linux-appimage-any-distro)
  - [Building from Source (Linux & Windows)](#building-from-source)
- [Using the Window & Keyboard Shortcuts](#using-the-window--keyboard-shortcuts)
- [Command-Line Interface](#command-line-interface)
- [File Locations, Storage & Security](#file-locations-storage--security)
- [Uninstalling](#uninstalling)
- [Privacy](#privacy)
- [Help & Issues](#help--issues)
- [License](#license)

---

## What Download Fast Does

- **Segmented Downloads with Live Rebalancing:** Fetches each file over **8 connections by default (up to 32)**. Whenever a connection finishes its chunk, it automatically takes over half of the largest remaining chunk so no connection sits idle. Servers that don't support byte ranges automatically get a single polite connection.
- **Survives Restarts & Crashes:** Progress is saved to SQLite every second alongside `<name>.part` files. Pause, close the app, or reboot your PC and resume right where you left off. Failed downloads retry with growing backoff pauses.
- **Mirrors & Automatic Failover:** Supply multiple URLs for the same file. Broken mirrors are skipped automatically, and any mirror reporting a mismatched file size is rejected.
- **Built-in SHA-256 Verification:** Paste an optional SHA-256 checksum (in the GUI or via `--sha256` in the CLI) and Download Fast verifies the finished file automatically.
- **Queue, Speed Limit & Daily Schedule:** Cap concurrent downloads, set a global bandwidth limit, or restrict transfers to a daily time window (for example `23:00–07:00`).
- **Tidy Auto-Sorted Folders:** Automatically organizes downloads into `Video`, `Music`, `Archives`, `Documents`, `Programs`, `Images`, and `Other`. Existing files are never overwritten.
- **Modern Native UI + Full CLI:** Native Rust + Slint desktop window with dark & light modes, **6 backgrounds** (*Space, Midnight, Ocean, Plum, Ember, Forest*), customizable dock & Windows 11 window frame colours, plus a full command-line tool that talks to the same running instance.
- **Polite to Servers:**
  - Respects HTTP `429` / `503` `Retry-After` responses.
  - Backs off and uses fewer connections when a server refuses or stalls.
  - Never opens more than **8 connections to a single host** across all active downloads (unless you explicitly request more on one download).
  - Identifies itself as `DownloadFast/<version>` and only downloads plain HTTP/HTTPS files — no DRM tricks.

---

## Browser Extensions

The Download Fast WebExtension (Manifest V3) hands downloads from your browser to the Download Fast program installed on the same computer via local-only **Native Messaging** (no data ever leaves your machine).

| Browser | Status | Direct Store Link |
|---|---|---|
| **Mozilla Firefox** *(≥ 128.0)* | ✅ Live | **[Install from Firefox Add-ons (AMO)](https://addons.mozilla.org/en-US/firefox/addon/download-fast/)** |
| **Microsoft Edge** | ✅ Live | **[Install from Microsoft Edge Add-ons](https://microsoftedge.microsoft.com/addons/detail/iaonjdfdcghggijldhoilheddddbannh)** |
| **Google Chrome & Brave** *(≥ 123)* | ✅ Live | **[Install from Chrome Web Store](https://chromewebstore.google.com/detail/download-fast/kimnhmehlpgdocpbdjpplgphbicfmbfo)** |

### Set Up in Mozilla Firefox

1. Install **Download Fast** on Windows or Linux first.
   - *Windows Installer / Linux `.deb` & `.rpm`:* registers Firefox native messaging automatically.
   - *Windows Portable ZIP / Linux AppImage:* run `downloadfast setup-browser` once (see platform guides below).
   - *Microsoft Store:* nothing to set up. Keep Download Fast open and the extension (0.1.1 or later) finds it.
2. Open the **[Download Fast Firefox Add-ons page](https://addons.mozilla.org/en-US/firefox/addon/download-fast/)** and click **Add to Firefox** → **Add**.
3. Start any download in Firefox, or right-click any link, video, or audio and choose **Save with Download Fast**.

*(Note: The signed Firefox Add-ons listing uses Gecko ID `downloadfast@downloadfast.app`. For offline/testing setups, the extension zip is also bundled in `extension/downloadfast-firefox-0.1.1.zip` on Windows or `/usr/share/downloadfast/extension/downloadfast-firefox-0.1.1.zip` on Linux.)*

### Set Up in Microsoft Edge

1. Install **Download Fast**, then close and reopen **Microsoft Edge**.
2. Edge displays *"New extension added"* — click **Turn on extension**.
3. If the prompt doesn't appear, open the **[Microsoft Edge Add-ons page](https://microsoftedge.microsoft.com/addons/detail/iaonjdfdcghggijldhoilheddddbannh)** and click **Get** → **Add extension**.
4. Done! Downloads now hand off automatically to Download Fast.

### Set Up in Chrome, Brave, or Chromium

1. Install **Download Fast**, then close and reopen **Chrome** (or Brave).
2. On Windows, Chrome may show *"New extension added"*: click **Enable extension**.
3. Otherwise open the **[Download Fast Chrome Web Store page](https://chromewebstore.google.com/detail/download-fast/kimnhmehlpgdocpbdjpplgphbicfmbfo)** and click **Add to Chrome**. Brave, Opera and other Chromium browsers install it from the same page.
4. Done! Downloads now hand off automatically to Download Fast.

You can also open all three store pages from the **Extensions** button at the bottom right of the Download Fast window.

- **Offline / testing:** the unpacked extension is still bundled (`extension\chrome` in the Windows install folder, `/usr/share/downloadfast/extension/downloadfast-chrome-0.1.1.zip` on Linux) and can be loaded from `chrome://extensions` with **Developer mode** → **Load unpacked**.
- **No extension needed on Windows:** With *Copied links* enabled (on by default), right-clicking any file download link and choosing **Copy link** automatically opens Download Fast's Add dialog pre-filled with the URL.

### Extension Behavior & Troubleshooting

- **Configurable handoff:** All browser downloads go to Download Fast by default. In the extension's options you can toggle interception off, set a minimum file size so small files stay in the browser, or add sites to a skip list.
- **Private windows & login-gated files:** Downloads from private/incognito windows stay in the browser. Download Fast never reads browser cookies, so files behind a website sign-in may fail — add those sites to the extension's skip list.
- **Automatic fallback:** If Download Fast cannot accept a download, it falls back cleanly to the browser.
- **Downloads still staying in the browser?**
  1. Confirm the extension is enabled on your browser's Extensions page.
  2. Click the Download Fast toolbar icon — it should launch or focus the desktop app.
  3. Run `downloadfast setup-browser` (or reinstall on Windows) to refresh native messaging manifests.
  4. Microsoft Store version: make sure Download Fast is open, then click **Check again** in the extension's settings.

---

## Windows Installation (Windows 10 & 11)

> **Live Release:** Windows `v0.1.1` installer and portable ZIP are available right now on the **[Releases page](https://github.com/danny19862025/download-fast/releases/latest)**, and Download Fast is also on the **[Microsoft Store](https://apps.microsoft.com/detail/9N9SD5556HLB)**.

### Option 1: Windows Installer *(Recommended)*

1. Download **[`DownloadFast-0.1.1-setup.exe`](https://github.com/danny19862025/download-fast/releases/download/v0.1.1/DownloadFast-0.1.1-setup.exe)** (~17 MB) from the [latest release](https://github.com/danny19862025/download-fast/releases/latest).
2. Run the installer.
   - **Windows SmartScreen note:** Because the installer is not yet code-signed, Windows SmartScreen may show a warning. Click **More info** → **Run anyway**.
3. Choose **Install for me only** *(requires no administrator rights)* or **Install for all users** on the first page.
4. What the installer sets up automatically:
   - Start Menu entry and optional Desktop shortcut.
   - Adds `downloadfast` to your `PATH` *(enabled by default)* so CLI commands work in any new PowerShell or Command Prompt window.
   - Registers native messaging for **Mozilla Firefox**, **Microsoft Edge**, **Google Chrome**, and **Brave**.
   - Places bundled extension files inside the `extension\` folder of your install directory.

### Option 2: Portable ZIP *(No Installation Required)*

1. Download **[`DownloadFast-0.1.1-windows-x64-portable.zip`](https://github.com/danny19862025/download-fast/releases/download/v0.1.1/DownloadFast-0.1.1-windows-x64-portable.zip)** (~22 MB) and extract it anywhere.
2. Double-click **`downloadfastw.exe`** to open the desktop window (no console window).
3. To connect your browser extensions (Firefox, Edge, Chrome, Brave), run once in PowerShell from the extracted folder:
   ```powershell
   .\downloadfast.exe setup-browser
   ```

**Windows executables included:**
- `downloadfastw.exe` — Launches the GUI window without a console window (used by shortcuts and browser extensions).
- `downloadfast.exe` — Command-line interface (`get`, `add`, `list`, `config`, `daemon`, `setup-browser`, etc.).


### Option 3: Microsoft Store

1. Open **[Download Fast on the Microsoft Store](https://apps.microsoft.com/detail/9N9SD5556HLB)** and click **Get** (or **Install**).
2. The Store installs it, signed, with no SmartScreen warning, and keeps it up to date. Download Fast's own update check isn't included in the Store version.
3. The `downloadfast` command works in any new terminal through a Store app alias.
4. **Browser extension:** works with Download Fast 0.1.2 or later from the Store and extension 0.1.1 or later, while Download Fast is open. Nothing to set up. When Download Fast is closed, downloads stay in the browser.

---

## Linux Installation & Dependencies

> **Release status note:** The `v0.1.0` GitHub Release currently ships Windows binaries, with native Linux release packages (`.deb`, `.rpm`, and universal `.AppImage`) produced by the Linux packaging pipeline coming to the [Releases page](https://github.com/danny19862025/download-fast/releases). Below are the exact dependencies and installation commands for every major Linux distribution.

### Linux Dependencies Matrix

Download Fast is a native **Rust + Slint** application using OpenGL, X11/xkbcommon windowing, and Fontconfig.

| Component / Purpose | Libraries / Tools Required | Needed When? |
|---|---|---|
| **GUI Runtime (Slint / OpenGL / X11)** | `fontconfig`, `libxkbcommon`, `libXcursor`, `libXrandr`, `libXi`, `Mesa / libGL` | Running `.deb`, `.rpm`, or compiled binary *(installed automatically by `.deb`/`.rpm`)* |
| **AppImage Support** | `FUSE 2` (`libfuse2t64` / `libfuse2` / `fuse2` / `fuse`) | Running the `.AppImage` without `--appimage-extract-and-run` |
| **Building Binary from Source** | **Rust (stable)**, C compiler (`gcc` / `build-essential`), `pkg-config`, plus `-dev` / `-devel` headers for the GUI libraries above | Compiling `downloadfast` with `cargo build --release` |
| **Building / Testing Browser Extensions** | **Node.js 18+** | Running `node --test extension/test` and `node extension/build.js` |

---

### Debian / Ubuntu / Linux Mint / Pop!_OS / Elementary OS

#### 1. Install the `.deb` package *(when Linux releases are published)*

```bash
sudo apt update
sudo apt install ./downloadfast_0.1.0-1_amd64.deb
```

*The `.deb` package connects the browser extension native-messaging bridge for every user automatically.*

#### 2. Runtime & AppImage Dependencies *(for minimal installs or AppImage)*

```bash
# Ubuntu 24.04+ / Debian 13+ (Trixie):
sudo apt update
sudo apt install -y libfontconfig1 libxkbcommon0 libxcursor1 libxrandr2 libxi6 libgl1 libfuse2t64

# Ubuntu 22.04 / Debian 12 (Bookworm) / Linux Mint 21:
sudo apt update
sudo apt install -y libfontconfig1 libxkbcommon0 libxcursor1 libxrandr2 libxi6 libgl1 libfuse2
```

#### 3. Build-from-Source Dependencies

```bash
sudo apt update
sudo apt install -y build-essential pkg-config libfontconfig1-dev libxkbcommon-dev \
  libxcursor-dev libxrandr-dev libxi-dev libgl1-mesa-dev
```

---

### Fedora / Nobara / RHEL / Rocky / AlmaLinux

#### 1. Install the `.rpm` package *(when Linux releases are published)*

```bash
sudo dnf install ./downloadfast-0.1.0-1.x86_64.rpm
```

*The `.rpm` package registers browser extensions system-wide automatically.*

#### 2. Runtime & AppImage Dependencies

```bash
sudo dnf install -y fontconfig libxkbcommon libXcursor libXrandr libXi mesa-libGL fuse fuse-libs
```

#### 3. Build-from-Source Dependencies

```bash
sudo dnf install -y gcc pkgconf-pkg-config fontconfig-devel libxkbcommon-devel \
  libXcursor-devel libXrandr-devel libXi-devel mesa-libGL-devel
```

---

### Arch Linux / EndeavourOS / CachyOS / Manjaro / Garuda

#### 1. Install Runtime, AppImage & Build Dependencies

```bash
sudo pacman -S --needed base-devel pkgconf fontconfig libxkbcommon \
  libxcursor libxrandr libxi mesa fuse2
```

*(Install Rust via `sudo pacman -S rustup && rustup default stable` and Node.js via `sudo pacman -S nodejs` if building from source.)*

#### 2. Run AppImage & Connect Browsers

```bash
chmod +x DownloadFast-0.1.0-x86_64.AppImage
./DownloadFast-0.1.0-x86_64.AppImage setup-browser
./DownloadFast-0.1.0-x86_64.AppImage
```

---

### openSUSE (Tumbleweed & Leap)

#### 1. Install the `.rpm` package *(when Linux releases are published)*

```bash
sudo zypper install ./downloadfast-0.1.0-1.x86_64.rpm
```

#### 2. Runtime, AppImage & Build Dependencies

```bash
sudo zypper install -y gcc pkg-config fontconfig-devel libxkbcommon-devel \
  libXcursor-devel libXrandr-devel libXi-devel Mesa-libGL-devel libfuse2
```

---

### Alpine Linux

```bash
sudo apk add build-base pkgconf fontconfig-dev libxkbcommon-dev \
  libxcursor-dev libxrandr-dev libxi-dev mesa-dev
```

*(For building from source on Alpine, also install `rust cargo nodejs` via `sudo apk add rust cargo nodejs`.)*

---

### Void Linux

```bash
sudo xbps-install -Sy base-devel pkg-config fontconfig-devel libxkbcommon-devel \
  libXcursor-devel libXrandr-devel libXi-devel MesaLib-devel fuse
```

*(For building from source on Void, install `rustup` or `rust cargo` and `nodejs`.)*

---

### Universal Linux AppImage (Any Distro)

Works across any x86_64 Linux distribution once the GUI runtime libraries (and FUSE 2) are available:

```bash
# Make executable and launch
chmod +x DownloadFast-0.1.0-x86_64.AppImage
./DownloadFast-0.1.0-x86_64.AppImage

# Connect Firefox, Edge, Chrome & Brave native messaging (run once; re-run if you move the file)
./DownloadFast-0.1.0-x86_64.AppImage setup-browser
```

> **Tip if your distro doesn't have FUSE 2 installed:** Run without FUSE by passing `--appimage-extract-and-run`:
> ```bash
> ./DownloadFast-0.1.0-x86_64.AppImage --appimage-extract-and-run
> ```

---

### Building from Source

> *Note: This public repository hosts the website, releases, documentation, and privacy policy. If you are building from the upstream Download Fast Rust source tree, use the prerequisites and commands below.*

#### Linux

Prerequisites: **Rust (stable)** (`rustup`), **Node.js 18+**, and your distro's build dependencies listed above.

```bash
cargo build --release            # outputs target/release/downloadfast
cargo test --workspace           # tests engine, CLI, bridge & window logic
node --test extension/test       # tests Manifest V3 WebExtension logic
node extension/build.js          # builds extension/dist/{firefox,chrome} & zips
bash packaging/build-packages.sh # builds dist/*.deb, *.rpm, *.AppImage
bash packaging/smoke-test.sh     # installs & verifies the .deb on Debian/Ubuntu
```

#### Windows

Prerequisites: **Rust (stable MSVC)** with **Visual Studio C++ Build Tools**, **Node.js 18+**, and **[Inno Setup 6](https://jrsoftware.org/isdl.php)**.

```powershell
powershell -ExecutionPolicy Bypass -File packaging\windows\build.ps1
# Outputs dist\DownloadFast-<version>-setup.exe and portable zip
```

---

## Using the Window & Keyboard Shortcuts

Launch **Download Fast** from your Start Menu / Applications launcher, or run `downloadfast` (`downloadfastw.exe` on Windows).

- **Header:** Animated self-drawing logo, active view title, and live summary metrics (*total downloads*, *currently downloading*, *aggregate speed*, *finished*).
- **Library Sidebar (Left):** Filter by state (*All*, *Active*, *Queued*, *Done*, *Failed*) or by file category (*Video*, *Music*, *Archives*, *Documents*, *Programs*, *Images*, *Other*). Each item includes a proportional share bar.
- **Floating Bottom Dock:** Hover any icon for its tooltip — **Add (`+`)**, **Resume**, **Pause**, **Remove**, **Move Up**, **Move Down**, **Open Folder**, **Pause All**, **Resume All**, and **Settings**.
- **Add Dialog (`+` or `Ctrl+N`):**
  - Paste one or multiple URLs (one per line).
  - Tick **These links are mirrors of the same file** to enable automatic mirror failover and size checks.
  - Optional custom filename, target folder, connection count (`1–32`), SHA-256 checksum, and *Add paused*.
- **Settings & 6 Themes:**
  - Configure download folder, automatic type sorting, concurrent downloads, connections per download, speed limit, daily time window, dark/light mode, and Windows clipboard link-catching.
  - **Colours:** Choose from **Space**, **Midnight**, **Ocean**, **Plum**, **Ember**, or **Forest** backgrounds, custom dock colour, and Windows 11 window frame colour (*Match* follows the background; *System* keeps the Windows default). Changes preview live — **Save** keeps them; **Cancel** or `Esc` restores the previous palette.

### Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+N` | Open the **Add downloads** dialog |
| `Space` | Pause or resume the selected download |
| `Delete` | Remove the selected download |
| `Double-click` | Open a finished file |
| `Esc` | Cancel Settings colour changes and revert |

---

## Command-Line Interface

The CLI, desktop window, and browser extensions all share the same running Download Fast instance. If the app isn't running, read-only commands like `list` query the SQLite database directly.

```bash
# Download immediately with a terminal progress bar (Ctrl+C pauses cleanly)
downloadfast get <link>

# Add one or more links to the queue (starts Download Fast in the background)
downloadfast add <link>...

# Add with mirror failover & SHA-256 verification
downloadfast add <link> -m <mirror1> -m <mirror2> --sha256 <hex>

# Add with custom connections, output directory, and filename
downloadfast add <link> -c 16 -o ~/ISOs --name debian.iso

# Inspect and control the queue
downloadfast list [--json]
downloadfast pause <id|all>
downloadfast resume <id|all>            # also retries failed downloads
downloadfast remove <id> [--delete-file]
downloadfast move <id> -1               # move earlier in queue (+1 for later)

# View and update settings
downloadfast config
downloadfast config --limit 2M --parallel 2 --connections 8 --schedule 23:00-07:00
downloadfast config --dir ~/Downloads --sort on --theme dark
downloadfast config --limit 0 --schedule off

# Run GUI, headless daemon, or manage browser integration
downloadfast gui                        # open the window (same as plain `downloadfast`)
downloadfast daemon                     # run headless without a window
downloadfast stop                       # stop the window or background daemon
downloadfast setup-browser [--remove]   # register or remove browser native messaging
```

---

## File Locations, Storage & Security

| Item | Windows | Linux |
|---|---|---|
| **Downloaded files** | `%USERPROFILE%\Downloads\<Type>\` | `~/Downloads/<Type>/` |
| **In-progress partial files** | `<filename>.part` next to destination | `<filename>.part` next to destination |
| **Download list & settings (SQLite)** | `%APPDATA%\downloadfast\downloadfast.db` | `~/.local/share/downloadfast/downloadfast.db` |
| **Local IPC connection & auth token** | `%APPDATA%\downloadfast\ipc.json` | `~/.local/share/downloadfast/ipc.json` *(user-only permissions)* |

- **Isolated profiles:** Set `DOWNLOADFAST_HOME=/path/to/folder` to keep a separate database, settings, and IPC file (useful for testing).
- **Local-only IPC security:** The CLI, GUI, and browser extensions communicate strictly over `127.0.0.1` using a random token stored in `ipc.json`, preventing other users on the machine from controlling your downloads.

---

## Uninstalling

### Windows

- **Installer version:** Open **Settings → Apps → Installed apps → Download Fast → Uninstall**. This automatically disconnects the browser native-messaging bridge.
- **Portable version:** Run `.\downloadfast.exe setup-browser --remove` and delete the extracted folder.
- **Remove saved download history & settings (optional):** Delete `%APPDATA%\downloadfast`.

### Linux

```bash
# Debian / Ubuntu / Mint / Pop!_OS
sudo apt remove downloadfast

# Fedora / RHEL / Nobara
sudo dnf remove downloadfast

# openSUSE
sudo zypper remove downloadfast

# If you used the AppImage and ran setup-browser manually:
./DownloadFast-0.1.0-x86_64.AppImage setup-browser --remove

# Optional: remove saved download list and settings
rm -rf ~/.local/share/downloadfast
```

---

## Privacy

Download Fast and its browser extensions collect **zero telemetry** — no accounts, no analytics, no ads, and no tracking. Neither the app nor the extensions ever send data to us or any third party. Read the full **[Privacy Policy](PRIVACY.md)**.

---

## Help & Issues

Found a bug or need help? **[Open an issue on GitHub](https://github.com/danny19862025/download-fast/issues)**.

---

## License

Released under the **MIT License**. See [LICENSE](LICENSE) for details.
