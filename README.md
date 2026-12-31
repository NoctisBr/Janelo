<img src="ui/icone.png" width="96" alt="Janelo icon">

# Janelo

**Borderless windows for games.** Janelo removes the border from windowed games and keeps your clicks where the mouse really is.

[Leia em português](README.pt-BR.md)

https://github.com/user-attachments/assets/974b5cb9-0fc1-4fc2-b7aa-a889b97aac67

![Janelo's main window](docs/screenshot-en.jpg)

## Why

When you play in windowed mode, the border takes up screen space and distracts you. Janelo removes it, leaving more room for the game and a cleaner monitor.

![The same game with and without its border](docs/before-after-en.jpg)

I had tried other tools and found their interfaces a bit confusing, so I wanted to make the simplest one I could. As a bonus, it can cover everything around the game in black, perfect for OLED monitors:

![The rest of the screen turning black around the game](docs/dim.gif)

## What it does

- Finds only the games you have open and keeps everything simple
- Removes the window border
- Realigns the mouse, with a stronger mode for stubborn games
- Move and resize the game easily by dragging it in the monitor preview
- Mutes the game when you Alt + Tab away
- Dims the surroundings: covers the rest of the screen in black while you play
- Remembers each game's settings, even after a restart
- Works with several games at once and on multiple monitors
- Global shortcuts, each one optional
- Settings backup, to save and recover them whenever you need
- 16 languages

![Several games arranged on one monitor](docs/multi-en.jpg)

## Install

1. Download `Janelo.zip` from the [Releases](https://github.com/NoctisBr/Janelo/releases/latest) page and extract it.
2. Run `Janelo.exe`. There is nothing to install.
3. Open your game in **windowed mode** and click **Remove border**.

The file isn't signed yet, so Windows may show an "unknown publisher" warning. Developed for Windows 11, 64-bit.

## Online games and anti-cheat

Janelo only uses ordinary Windows window functions. It never reads or changes a game's memory or files. Even so, nobody can guarantee how each anti-cheat reacts. Use it in online games at your own discretion.

## Help and ideas

Found a problem or have a suggestion? Open an [issue](https://github.com/NoctisBr/Janelo/issues), so the answer can help others too. If you prefer, write to janelo.app@gmail.com.

## Support

The GitHub version is free and will stay that way. If it helped you, you can [buy me a coffee on Ko-fi](https://ko-fi.com/sergiomarcolijr).

## Settings

Saved in `%APPDATA%\Janelo\config.json`. Janelo doesn't connect to the internet or collect any data.

In **Settings > Settings backup** you can choose a folder, and Janelo saves a file there with all your settings. Tip: use the folder of a cloud service. After reinstalling Windows, choose the same folder and click **Use the backup**.

## Translations

The texts are in [`idiomas`](idiomas), one JSON file per language. Fixes from native speakers are very welcome. A build stops if a language is missing a sentence.

## Build

You need Rust with the `x86_64-pc-windows-gnu` target and MinGW-w64 on your PATH.

```
cargo build --release --target x86_64-pc-windows-gnu
```

The links and e-mail shown in the About screen come from `projeto.json`. An empty field hides its button.

## License

Copyright (c) 2026 Sérgio Marçoli Jr. Janelo is licensed under the [GNU GPL, version 3](LICENSE): you can use, study, change and share it. If you distribute a copy or a modified version, free or paid, it must stay under the GPLv3 with its source code available. Versions 1.0.0 and 1.1.0 were released under the MIT license.

The interface is made with [Slint](https://slint.dev), used under the GPLv3, and the font is [Figtree](https://github.com/erikdkennedy/figtree), under the SIL Open Font License. See [THIRD-PARTY.txt](THIRD-PARTY.txt).

The game names and icons in the images belong to their owners. Janelo is not affiliated with them.

Built with the help of Claude.
