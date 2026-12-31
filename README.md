<div align="center">

<img src="docs/img/banner.png" alt="Visión, the assistant for your Windows PC" width="100%">

**Talk to your PC. It answers, shows you what it is about to do, and only then does it.**

[![Latest release](https://img.shields.io/github/v/release/nico-thompson/Vision?label=release&color=8ec9f0)](https://github.com/nico-thompson/Vision/releases/latest)
[![License: GPL v3](https://img.shields.io/badge/license-GPL--3.0-e8a33d)](LICENSE)
![Windows 10 and 11, 64-bit](https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-3a3f47)
![Made with Rust](https://img.shields.io/badge/made%20with-Rust-3a3f47)

[**Download**](https://github.com/nico-thompson/Vision/releases/latest) · [What you can say](#what-you-can-say) · [Privacy](#privacy) · [Build it](#build-it-yourself) · [**Español**](README.es.md)

</div>

<br>

<div align="center"><img src="docs/img/demo.gif" alt="Someone types “how is my PC?” and Visión answers with live readings" width="860"></div>

<br>

Visión is an assistant for Windows. You write or speak the way you normally would, and it opens programs, plays music, records the screen, explains why the PC feels slow and cleans up what you choose. It runs as **one process**, works **without an account**, and understands you **on your own PC**.

## What you can say

| You say | Visión |
| --- | --- |
| *“Why is my PC slow?”* | Looks at real readings and gives up to three causes, each with its fix |
| *“Open Discord”* · *“go to YouTube”* | Finds the program or page, and asks when two things match |
| *“Play Bohemian Rhapsody”* | Opens it in your browser |
| *“Record the screen”* | Records to MP4, with sound, until you say stop |
| *“Clean up the PC”* | Lists every item and its size, and waits for your yes |
| *“Close it”* · *“the second one”* | Follows the conversation |
| *“When I say wsp I mean WhatsApp”* | Remembers it, on your PC, until you tell it to forget |
| *“Don't close Discord”* | Leaves it as it is, and says so |

There is no language model behind it. Some 4,100 sentence patterns in six languages, plus fuzzy matching for typos, turn what you say into one action from a closed list. It cannot run a command it made up.

## A closer look

<table>
<tr>
<td width="50%"><img src="docs/img/en-pc.png" alt="Live readings of the PC"></td>
<td width="50%"><img src="docs/img/en-limpieza.png" alt="Cleanup screen with every item listed before deleting"></td>
</tr>
<tr>
<td><b>Your PC, live.</b> Processor, memory, graphics card, disks and network, and one button that releases idle memory and shows the measured before and after.</td>
<td><b>Cleanup you can read.</b> What it is, where it is and how much it weighs. Anything doubtful is set apart and left unticked.</td>
</tr>
<tr>
<td><img src="docs/img/en-programas.png" alt="Programs screen"></td>
<td><img src="docs/img/en-modos.png" alt="Modes screen"></td>
</tr>
<tr>
<td><b>Programs.</b> What uses the most, what starts with Windows, what can be updated, and uninstalling with a look at what was left behind.</td>
<td><b>Modes and routines.</b> Game, work and night, set up your way.</td>
</tr>
</table>

<sub>Screens taken on a test machine, with sample programs.</sub>

**Also inside:** a disk map and duplicate finder, a game library with save backups, notes, your own phrases (*“when I say let's play, open Steam”*), a floating performance meter, quick fixes for sound and internet, light and dark themes, and three text sizes.

**Voice orders.** Press <kbd>Ctrl</kbd> <kbd>Alt</kbd> <kbd>A</kbd> or, if you turn it on, say “Hola Visión”. Speech is recognised on your PC by a model you download once (466 MB), only if you want it.

**Languages.** Spanish, English, Portuguese, French, Italian and German. The translations have not been reviewed by native speakers yet: corrections are very welcome.

## What it will not do

- **Delete or close anything without showing you first.** Large files and duplicates go to the Recycle Bin. Temporary files are deleted for good, after your yes.
- **Touch your personal files on its own.** Documents, Downloads, Desktop, Pictures, Videos, Music and OneDrive are never part of a cleanup.
- **Turn off Defender, Windows Update or the firewall,** or sweep the registry to “optimise” it.
- **Promise more FPS.** It shows what it measured, and says so when it does not know.

It starts in **simulation mode**: it shows what it would do and changes nothing until you switch it off.

## Privacy

No account, no telemetry, no ads. Your settings, notes and history stay in `%LOCALAPPDATA%\Vision`. Visión goes online to check this page for a new version, to download the speech model if you ask for it, and when you ask for something that needs the internet. [The full list is short.](PRIVACY.md)

## Install

1. Download `Vision-instalador.exe` from the [latest release](https://github.com/nico-thompson/Vision/releases/latest).
2. Open it. **Windows will probably say “Windows protected your PC”.** Visión does not carry a Windows signature yet, so Windows does not recognise it. To go on, choose *More info*, then *Run anyway*.
3. If you would rather check first, compare the file with the SHA-256 on the release page:
   ```powershell
   Get-FileHash .\Vision-instalador.exe
   ```

Needs 64-bit Windows 10 or 11. Intel or AMD processor, and an NVIDIA, AMD or Intel graphics card. To remove it, use *Installed apps* in Windows.

## Where it stands

Visión is young, and version numbers below 1.0 mean it. Most of the testing happens in an emulated Windows (Wine); the rest, on one real Windows 11 PC with an NVIDIA card.

| Seen working on a real PC | Not confirmed on a real PC yet |
| --- | --- |
| The window and its 3D gem, in one process | AMD and Intel graphics cards |
| Releasing memory | “Hola Visión” with a real voice, in a call or inside a game |
| Opening pages | Recording at a lower resolution with a game running |
| Recording the screen at 60 fps | Windows 10 |

On that PC, version 0.4.3 used about 190 MB with its window open. If something fails on yours, [tell us](https://github.com/nico-thompson/Vision/issues/new/choose): it is the most useful thing you can do for the project.

## Build it yourself

Visión is cross-compiled from Linux.

```bash
sudo apt install mingw-w64 nsis
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu -p vision-ventana
ventana/instalador/arma.sh target/x86_64-pc-windows-gnu/release/vision.exe Vision-instalador.exe voz
```

| Folder | What it holds |
| --- | --- |
| [`motor/`](motor) | The engine: everything that reads or changes the PC, and the understanding of orders |
| [`ventana/`](ventana) | The window, drawn with Slint and OpenGL, and the installer |
| [`color/`](color) | The per-pixel work of the screen recorder |
| [`voz/`](voz) | The libraries that recognise speech |

[How it works inside](docs/COMO-FUNCIONA.md) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Changes](CHANGELOG.md)

## Credits

Made by **Nico Thompson**. [GPL-3.0](LICENSE).

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-light.svg)](https://slint.dev)

The window is made with [Slint](https://slint.dev). Speech runs on [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx), [ONNX Runtime](https://github.com/microsoft/onnxruntime) and [Silero VAD](https://github.com/snakers4/silero-vad), with models by NVIDIA. The typeface is [Geist](https://github.com/vercel/geist-font). [All the licences.](THIRD_PARTY.md)
