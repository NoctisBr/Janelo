<img src="ui/icone.png" width="96" alt="Janelo icon">

# Janelo

**Borderless windows for games.** Janelo removes the border from windowed games and keeps your clicks where the mouse really is.

[Leia em português](README.pt-BR.md)

![Janelo's main window](docs/screenshot-en.png)

## Why

When a tool strips a game's border, many games keep using the old window size to work out where the mouse is, so clicks land in the wrong place. Janelo makes the game notice the new size, then checks that the change held.

## What it does

- Finds open games on its own and lists each one only once
- Removes the border, and puts it back even after you restart the app
- Realigns the mouse, with a stronger mode for stubborn games
- Full screen, same size as before, or a size you choose
- Move and resize the game by dragging a small drawing of your monitor
- Per-game options: apply on launch, lock the mouse, dim the rest of the screen, mute when you switch away
- Saved games sorted by recent, name or your own groups
- Several games at once: side by side, one large or in a grid
- Global shortcuts, each one optional
- Light and dark themes
- 16 languages

![Several games arranged on one monitor](docs/multi-en.png)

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

Janelo is free and will stay that way. If it helped you, you can [buy me a coffee on Ko-fi](https://ko-fi.com/sergiomarcolijr).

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

[MIT](LICENSE). The interface is made with [Slint](https://slint.dev), used under its royalty-free license, and the font is [Figtree](https://github.com/erikdkennedy/figtree), under the SIL Open Font License. See [THIRD-PARTY.txt](THIRD-PARTY.txt).

Built with the help of Claude.
