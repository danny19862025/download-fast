<div align="center">

# Download Fast

### 🌐 **[Visit the Official Website → danny19862025.github.io/download-fast](https://danny19862025.github.io/download-fast/)**

A fast, polite, open-source download manager for **Windows** and **Linux**, written in **Rust** with a native **Slint** interface, full **CLI**, and official browser extensions for **Mozilla Firefox** and **Microsoft Edge**.

[![Website](https://img.shields.io/badge/Website-Live%20Showcase-14b8a6?style=for-the-badge&logo=githubpages&logoColor=white)](https://danny19862025.github.io/download-fast/)
[![Release](https://img.shields.io/badge/Version-v0.1.7-0f766e?style=for-the-badge&logo=github&logoColor=white)](https://github.com/danny19862025/download-fast/releases/latest)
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

![Download Fast window, dark theme](docs/screenshot.png)

<details>
<summary>Light theme</summary>

![Download Fast window, light theme](docs/screenshot-light.png)

</details>

</div>

---

## Table of Contents

- [What Download Fast Does](#what-download-fast-does)
- [Browser Extensions (Firefox, Edge, Chrome & Brave)](#browser-extensions)
- [Windows Installation (Windows 10 & 11)](#windows-installation-windows-10--11)
- [Linux Installation & Dependencies (All Distros)](#linux-installation--dependencies)
  - [Step 1 — Build tools & libraries (every distro)](#step-1--install-the-build-tools-and-libraries)
  - [Step 2 — Install Rust](#step-2--install-rust)
  - [Step 3 — Download and build](#step-3--download-and-build-download-fast)
  - [Step 4 — Install for your user](#step-4--install-it-for-your-user)
  - [Step 5 — Connect browsers and start](#step-5--connect-your-browsers-and-start-it)
  - [Updating](#updating)
  - [Building from Source (developers)](#building-from-source-developers)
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
- **Optional Sorting by Type:** Turn on **Settings → General → Sort downloads into folders by type** to put music into `Music`, videos into `Video`, and so on for `Archives`, `Documents`, `Programs`, `Images`, and `Other`. It is off by default. Existing files are never overwritten.
- **Modern Native UI + Full CLI:** Native Rust + Slint desktop window with dark & light modes, **7 dark backgrounds** (*Black, Ink, Midnight, Ocean, Plum, Ember, Forest*), a theme builder for your own colours, customizable dock & Windows 11 window frame colours, plus a full command-line tool that talks to the same running instance.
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
   - *Windows Installer:* registers Firefox native messaging automatically.
   - *Windows Portable ZIP / Linux:* run `downloadfast setup-browser` once (see platform guides below).
   - *Microsoft Store:* nothing to set up. Keep Download Fast open and the extension (0.1.1 or later) finds it.
2. Open the **[Download Fast Firefox Add-ons page](https://addons.mozilla.org/en-US/firefox/addon/download-fast/)** and click **Add to Firefox** → **Add**.
3. Start any download in Firefox, or right-click any link, video, or audio and choose **Save with Download Fast**.

*(Note: The signed Firefox Add-ons listing uses Gecko ID `downloadfast@downloadfast.app`. For offline/testing setups, the extension zip is also bundled in `extension/downloadfast-firefox-0.1.1.zip` on Windows or, on Linux, `extension/dist/downloadfast-firefox-0.1.1.zip` after running `node extension/build.js` in the source folder.)*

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

You can also open all three store pages from the gear at the bottom right of the Download Fast window: **Settings → Browser extension**.

- **Offline / testing:** the unpacked extension is still bundled (`extension\chrome` in the Windows install folder, `extension/dist/chrome` on Linux after running `node extension/build.js`) and can be loaded from `chrome://extensions` with **Developer mode** → **Load unpacked**.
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

> **Live Release:** Windows `v0.1.7` installer and portable ZIP are available right now on the **[Releases page](https://github.com/danny19862025/download-fast/releases/latest)**, and Download Fast is also on the **[Microsoft Store](https://apps.microsoft.com/detail/9N9SD5556HLB)**.

### Option 1: Windows Installer *(Recommended)*

1. Download **[`DownloadFast-0.1.7-setup.exe`](https://github.com/danny19862025/download-fast/releases/download/v0.1.7/DownloadFast-0.1.7-setup.exe)** (~17 MB) from the [latest release](https://github.com/danny19862025/download-fast/releases/latest).
2. Run the installer.
   - **Windows SmartScreen note:** Because the installer is not yet code-signed, Windows SmartScreen may show a warning. Click **More info** → **Run anyway**.
3. Choose **Install for me only** *(requires no administrator rights)* or **Install for all users** on the first page.
4. What the installer sets up automatically:
   - Start Menu entry and optional Desktop shortcut.
   - Adds `downloadfast` to your `PATH` *(enabled by default)* so CLI commands work in any new PowerShell or Command Prompt window.
   - Registers native messaging for **Mozilla Firefox**, **Microsoft Edge**, **Google Chrome**, and **Brave**.
   - Places bundled extension files inside the `extension\` folder of your install directory.

### Option 2: Portable ZIP *(No Installation Required)*

1. Download **[`DownloadFast-0.1.7-windows-x64-portable.zip`](https://github.com/danny19862025/download-fast/releases/download/v0.1.7/DownloadFast-0.1.7-windows-x64-portable.zip)** (~22 MB) and extract it anywhere.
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

> **Important: there is no ready-made Linux download yet.** The [Releases page](https://github.com/danny19862025/download-fast/releases) only has Windows files (`.exe` and `.zip`). There is no `.AppImage`, `.deb` or `.rpm` to download, so commands like `chmod +x DownloadFast-…AppImage` will fail with *No such file or directory*.
>
> On Linux you **build Download Fast from source**. It takes about 5 minutes and works on any x86_64 or ARM64 distribution. The steps below install it for your user only (no root needed after step 1), and it then appears in your app launcher like any other app.

### Step 1 — Install the build tools and libraries

Download Fast is a native **Rust + Slint** app. It needs a C compiler, `pkg-config`, `git`, `curl` and the development headers for Fontconfig, xkbcommon, X11 (Xcursor, Xrandr, Xi) and OpenGL. Run the command for your distro:

<img src="https://cdn.simpleicons.org/debian/D70A53" width="16" height="16" alt="" valign="middle" /> **Debian / Ubuntu / Linux Mint / Pop!_OS / elementary OS**

```bash
sudo apt update
sudo apt install -y build-essential pkg-config git curl libfontconfig1-dev libxkbcommon-dev \
  libxcursor-dev libxrandr-dev libxi-dev libgl1-mesa-dev
```

<img src="https://cdn.simpleicons.org/fedora/51A2DA" width="16" height="16" alt="" valign="middle" /> **Fedora / Nobara / RHEL / Rocky / AlmaLinux**

```bash
sudo dnf install -y gcc pkgconf-pkg-config git curl fontconfig-devel libxkbcommon-devel \
  libXcursor-devel libXrandr-devel libXi-devel mesa-libGL-devel
```

<img src="https://cdn.simpleicons.org/archlinux/1793D1" width="16" height="16" alt="" valign="middle" /> **Arch Linux / EndeavourOS / CachyOS / Manjaro / Garuda**

```bash
sudo pacman -S --needed base-devel pkgconf git fontconfig libxkbcommon \
  libxcursor libxrandr libxi mesa rustup
```

<img src="https://cdn.simpleicons.org/opensuse/73BA25" width="16" height="16" alt="" valign="middle" /> **openSUSE (Tumbleweed & Leap)**

```bash
sudo zypper install -y gcc pkg-config git curl fontconfig-devel libxkbcommon-devel \
  libXcursor-devel libXrandr-devel libXi-devel Mesa-libGL-devel
```

<img src="https://cdn.simpleicons.org/gentoo/9F92E8" width="16" height="16" alt="" valign="middle" /> **Gentoo**

```bash
sudo emerge --ask --noreplace virtual/pkgconfig dev-vcs/git net-misc/curl media-libs/fontconfig x11-libs/libxkbcommon \
  x11-libs/libXcursor x11-libs/libXrandr x11-libs/libXi media-libs/mesa
```

<img src="https://cdn.simpleicons.org/alpinelinux/3B9EFF" width="16" height="16" alt="" valign="middle" /> **Alpine Linux**

```bash
sudo apk add build-base pkgconf git curl fontconfig-dev libxkbcommon-dev \
  libxcursor-dev libxrandr-dev libxi-dev mesa-dev
```

<img src="https://cdn.simpleicons.org/voidlinux/5CB88A" width="16" height="16" alt="" valign="middle" /> **Void Linux**

```bash
sudo xbps-install -Sy base-devel pkg-config git curl fontconfig-devel libxkbcommon-devel \
  libXcursor-devel libXrandr-devel libXi-devel MesaLib-devel
```

### Step 2 — Install Rust

Use **rustup** to get a current stable Rust. Distro `cargo` packages are often too old.

<img src="https://cdn.simpleicons.org/archlinux/1793D1" width="16" height="16" alt="" valign="middle" /> **Arch Linux / EndeavourOS / CachyOS / Manjaro / Garuda** *(rustup was installed in step 1)*

```bash
rustup default stable
```

**Every other distro (Debian, Ubuntu, Fedora, openSUSE, Gentoo, Alpine, Void)**

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
```

Then **close and reopen your terminal** so `cargo` is on your `PATH`, and check it with `cargo --version`.

### Step 3 — Download and build Download Fast

```bash
git clone https://github.com/danny19862025/download-fast.git
cd download-fast
cargo build --release --locked -p downloadfast
```

The finished program is `target/release/downloadfast`.

### Step 4 — Install it for your user

Copy the program, launcher entry and icons into your home folder (these commands work in bash, zsh and fish):

```bash
install -Dm755 target/release/downloadfast ~/.local/bin/downloadfast
install -Dm644 packaging/downloadfast.svg ~/.local/share/icons/hicolor/scalable/apps/downloadfast.svg
install -Dm644 packaging/downloadfast.png ~/.local/share/icons/hicolor/256x256/apps/downloadfast.png
mkdir -p ~/.local/share/applications
sed "s|^Exec=downloadfast|Exec=$HOME/.local/bin/downloadfast|" packaging/downloadfast.desktop \
  > ~/.local/share/applications/downloadfast.desktop
```

### Step 5 — Connect your browsers and start it

```bash
~/.local/bin/downloadfast setup-browser
~/.local/bin/downloadfast
```

`setup-browser` registers Firefox, Chrome, Chromium, Brave, Edge, and Vivaldi (printing one line for each browser it connected), and the second command opens the window. Then install the extension from your browser's store (see [Browser Extensions](#browser-extensions)).

**Download Fast** now also appears in your app launcher. If it doesn't show up right away, log out and back in.

> **Tip:** to type just `downloadfast` in a terminal, make sure `~/.local/bin` is on your `PATH`. Most distros already do this. If not, add `export PATH="$HOME/.local/bin:$PATH"` to `~/.bashrc` or `~/.zshrc`, or run `fish_add_path ~/.local/bin` in fish.

### Updating

No need to run `git clone` again. Pull the latest version inside your existing `download-fast` folder, rebuild, and replace the installed binary (if you cloned it somewhere other than `~/download-fast`, replace the path in `cd`):

```bash
cd ~/download-fast && \
git pull && \
cargo build --release --locked -p downloadfast && \
install -Dm755 target/release/downloadfast ~/.local/bin/downloadfast
```

### Linux Dependencies Reference

| Component / Purpose | Libraries / Tools Required | Needed When? |
|---|---|---|
| **GUI runtime (Slint / OpenGL / X11)** | `fontconfig`, `libxkbcommon`, `libXcursor`, `libXrandr`, `libXi`, Mesa / `libGL` | Running `downloadfast` (already present on almost every desktop) |
| **Building from source** | **Rust (stable)** via rustup, C compiler, `pkg-config`, `git`, and the `-dev` / `-devel` headers of the libraries above | Step 1–3 above |
| **Building / testing the browser extensions** | **Node.js 18+** | Only for developers running `node extension/build.js` or the extension tests |

---

### Building from Source (developers)

#### Linux

Prerequisites: the tools from [Step 1](#step-1--install-the-build-tools-and-libraries) and [Step 2](#step-2--install-rust), plus **Node.js 18+**.

```bash
cargo build --release            # outputs target/release/downloadfast
cargo test --workspace           # tests engine, CLI, bridge & window logic
node --test extension/test       # tests Manifest V3 WebExtension logic
node extension/build.js          # builds extension/dist/{firefox,chrome} & zips
bash packaging/build-packages.sh # builds your own dist/*.deb, *.rpm, *.AppImage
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
- **Removing several at once:** Tick downloads in the list, or tick the box in the list header for all of them, then press **Remove**. Files on disk are kept unless you choose to delete them too.
- **Floating Bottom Dock:** Hover any icon for its tooltip — **Add (`+`)**, **Resume**, **Pause**, **Remove**, **Move Up**, **Move Down**, **Open Folder**, **Pause All**, and **Resume All**.
- **Gear (Bottom Right):** Opens **Settings**, with the *General*, *Theme*, *Browser extension*, and *About* pages.
- **Add Dialog (`+` or `Ctrl+N`):**
  - Paste one or multiple URLs (one per line).
  - Tick **These links are mirrors of the same file** to enable automatic mirror failover and size checks.
  - Optional custom filename, target folder, connection count (`1–32`), SHA-256 checksum, and *Add paused*.
- **Settings:**
  - **General:** Download folder, sorting into folders by type (off by default), concurrent downloads, connections per download, speed limit, daily time window, and opening at sign-in.
  - **Browser extension:** Store links and steps for connecting your browser, plus Windows clipboard link-catching.
  - **Theme:** Dark, Light, Match Windows, or **My own**, where you pick the window, panel and accent colours and the text adjusts to stay readable. Dark has **Black** (the default), **Ink**, **Midnight**, **Ocean**, **Plum**, **Ember**, and **Forest** backgrounds. Every theme has a dock colour and Windows 11 window frame colour (*Match* follows the background; *System* keeps the Windows default). Changes preview live — **Save** keeps them; **Cancel** or `Esc` restores the previous palette.

### Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+N` | Open the **Add downloads** dialog |
| `Space` | Pause or resume the selected download |
| `Ctrl+A` | Tick every download in the list, or untick them all |
| `Delete` | Remove the ticked downloads, or the selected one if none are ticked |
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
| **Downloaded files** | `%USERPROFILE%\Downloads\` (`\<Type>\` when sorting is on) | `~/Downloads/` (`<Type>/` when sorting is on) |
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
# Disconnect the browsers, then remove the program, launcher entry and icons
~/.local/bin/downloadfast setup-browser --remove
rm -f ~/.local/bin/downloadfast ~/.local/share/applications/downloadfast.desktop \
  ~/.local/share/icons/hicolor/scalable/apps/downloadfast.svg \
  ~/.local/share/icons/hicolor/256x256/apps/downloadfast.png

# Optional: remove saved download list and settings
rm -rf ~/.local/share/downloadfast
# You can also delete the download-fast folder you cloned in step 3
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
