<img src="resources/icons/rustbuddy.png" width="72" alt="RB">

# RustBuddy
RustBuddy is a Windows x64 tray utility for the game Rust. Hotkey toggle gamma correction for darker game scenes and enable a custom overlay crosshair. RustBuddy also comes with a handy ingame overlay raid explosive calculatur.


![](doc/resource/showcase.gif)


### Installation
[Download](https://github.com/julian-bruyers/RustBuddy/releases/latest) and run the latest MSI.


### Languages
- 🇬🇧 English
- 🇩🇪 Deutsch
- 🇨🇳 简体中文
- 🇮🇳 हिन्दी
- 🇪🇸 Español
- 🇫🇷 Français
- 🇸🇦 العربية


### Default Hotkeys

| Hotkey | Action | Scope |
| --- | --- | --- |
| <kbd>F9</kbd> | Toggle the crosshair | Rust in focus |
| <kbd>F10</kbd> | Toggle gamma correction | Rust in focus |
| <kbd>Ctrl</kbd> + <kbd>F10</kbd> | Restore original gamma | Global |


---

> [!WARNING]
> Warning & Limitations
> RustBuddy uses external Windows APIs. It does not inject code into Rust or read game memory. This does not constitute approval by Facepunch, a server operator or Easy Anti-Cheat. [Facepunch describes boosting night visibility as unfair](https://rust.facepunch.com/news/lighting-the-way). Check applicable game and server rules. A display curve cannot recover missing detail in black pixels.

---


### Build
Install the tools in the [Windows build guide](doc/How%20to%20Build%20-%20Windows.md)

```powershell
task setup
task bundle
```

Run `task showcase` to [regenerate the preview GIF](doc/How%20to%20Build%20-%20Windows.md#preview-gif) or use **Actions → Preview GIF** on GitHub.


### License
`RustBuddy` is licensed under the GNU General Public License, version 3 [(GPL-3.0-only)](LICENSE).

For  third-party notices and dependencies refer to the [NOTICE.md](resources/package/NOTICE.md).
