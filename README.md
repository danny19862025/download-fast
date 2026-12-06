# Download Fast

A fast, polite download manager for Windows (Linux coming), with a browser extension for Chrome, Edge and Firefox.

![Download Fast](docs/screenshot.png)

## Download

Get the latest installer from the **[Releases page](https://github.com/danny19862025/download-fast/releases/latest)**: `DownloadFast-<version>-setup.exe`.

- Installs for your account without administrator rights. Windows SmartScreen may warn that the installer is unsigned: choose *More info* → *Run anyway*.
- There is also a portable zip: unpack it anywhere and run `downloadfastw.exe`.

## What it does

- **Faster:** each file is fetched over several connections at once (8 by default, up to 32).
- **Steadier:** pause and resume at any time, even after a restart; failed downloads can be retried; broken mirrors are skipped; optional SHA-256 check.
- **Tidy:** files are sorted into Video, Music, Archives, Documents, Programs and Images folders.
- **In control:** a queue, a speed limit and a daily time window.
- **Polite to servers:** it respects "slow down" answers and never opens more than 8 connections to one server.
- **Browser:** downloads you start in the browser go to Download Fast (with the extension), and copying a link to a file offers to download it.

## Browser extension

The extension hands downloads from the browser to the Download Fast program on the same computer. It needs the program installed.

## Privacy

Download Fast and its extension send nothing to us or anyone else. See the [privacy policy](PRIVACY.md).

## Help

Found a problem? [Open an issue](https://github.com/danny19862025/download-fast/issues).

## License

MIT. See [LICENSE](LICENSE).
