# Borderless RS

A lightweight Windows tool that makes windowed games borderless fullscreen with one click.

![Borderless RS](assets/screenshot.png)

## Download

[![Download BorderlessRS for Windows x64](https://img.shields.io/badge/Download-Windows%20x64%20.exe-2ea44f?style=for-the-badge)](https://github.com/Sklpp3r/Borderless-RS/releases/latest/download/BorderlessRS-x64.exe)

A single portable `.exe` with no installer. Download it and run it.
All versions are on the [Releases](https://github.com/Sklpp3r/Borderless-RS/releases) page.

> Windows SmartScreen may warn about an unknown publisher because the exe is not code-signed.
> Click **More info → Run anyway**.

## Usage

1. Set the game to **Windowed** mode in its own graphics settings.
2. Start the game.
3. In Borderless RS, click **Make Borderless** next to it (a green dot means it is running).

If the game runs as administrator, run Borderless RS as administrator too.

Settings are stored in `%APPDATA%\BorderlessRS\config.json`.

## How it works

Borderless RS only uses standard Windows window APIs. It changes a window's style
(removing the title bar and border) and its size and position.

- It does **not** inject code or DLLs into games.
- It does **not** read or write game memory.
- To find a window's `.exe`, it opens the process with `PROCESS_QUERY_LIMITED_INFORMATION`,
  the lowest access level Windows offers.

No third-party tool can be guaranteed safe with every anti-cheat, so for competitive games
prefer the game's own borderless option if it has one.

## Building from source

Requires [Rust](https://rustup.rs) 1.88 or newer.

```sh
git clone https://github.com/Sklpp3r/Borderless-RS
cd Borderless-RS
cargo build --release
# -> target/release/BorderlessRS.exe
```

## License

[MIT](LICENSE) © [Sklpp3r](https://github.com/Sklpp3r)

Inspired by [Borderless Gaming](https://github.com/andrewmd5/Borderless-Gaming), but written from scratch and not affiliated with it.
The screenshot uses made-up sample games (`cargo run --features demo`).
