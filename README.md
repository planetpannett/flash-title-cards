# Flash Title Cards

<p align="center"><img src="logo.png" alt="Flash Title Cards logo" width="128"></p>

Makes title cards for the episodes on your Plex server and uploads them. A title card is the
picture Plex shows for each episode. Flash Title Cards is a Windows desktop rebuild of
[TitleCardMaker](https://github.com/CollinHeist/TitleCardMaker), written in Rust. It has all 34
of TitleCardMaker's card styles, and the cards come out the same because they're drawn by
ImageMagick with the same instructions. It also has 9 styles of its own: Cinema, Split Panel,
Glass Pill, Neon, VHS, Big Number, Corner Title, Logo Magazine and Snapshot.

<p align="center">
  <img src="docs/screenshots/library.png" alt="Flash Title Cards library with the library filter and a Continue banner for new episodes" width="820">
</p>

<p align="center">
  <img src="docs/screenshots/editor.png" alt="Style editor: the Comic Book title and its box being dragged to the centre of the card" width="820">
</p>

<p align="center">
  <img src="docs/screenshots/styles.png" alt="Card styles page with a live preview of the Glass Pill style" width="49%">
  <img src="docs/screenshots/settings.png" alt="Settings for Plex, Sonarr, episode pictures, cards and automation" width="49%">
</p>

## All 43 styles

TitleCardMaker's 34 and Flash Title Cards' own 9, each drawn from the same sample photo:

<p align="center">
  <img src="docs/screenshots/styles-grid.jpg" alt="Every card style drawn from one sample photo" width="900">
</p>

## What it does

* **Library**: shows your Plex TV shows and how many cards each one has. If they come from
  more than one Plex library (TV Shows, Anime…), you can look at one library at a time, and
  show only the series with cards, or without. Pick a
  show and a season to see its cards: Uploaded, Created, Missing or Out of date. **Create
  missing cards** and **Upload all to Plex** work on one series. Right-click a card to make it
  again, upload it, open it or show it in its folder.
* **Continue**: a series remembers the style you gave it. When Plex has new episodes,
  **Continue** makes just their cards in that style, and **Continue all** does every series in
  the library you're looking at.
* **Card styles**: has all 43 styles with an example of each. You can preview a style on one
  of your own episodes and change its font, colours, sizes, season and episode text and the
  style's own options. Then set it as the default, or apply it to some of your series.
* **Style editor**: drag and resize a style's title, its season and episode text, and the
  boxes, bars and lines it draws. Text snaps to the centre lines and can be locked to them,
  boxes follow their text (or move on their own), and with **Redraw automatically** off you
  get a quick preview until you press **Redraw**. Your edits are saved with the style, and
  **Reset to its default** puts the style back to how it came.
* **Colour picker** next to every colour option, with a hex box.
* **Copy card style**: right-click a card or series to copy its style, then paste it onto
  another series (or copy it as text to keep or share).
* **Settings**:
  * Plex, plus Sonarr if you want only the series Sonarr is monitoring
  * TMDB stills, for episodes Plex has no picture for
  * The cards folder, card size and file format
  * Blur or greyscale for episodes you haven't watched yet
* **Automation**: a small system tray part fills in missing cards every night and checks for
  new episodes every hour. It can upload new cards to Plex straight away and start with
  Windows.

Each episode's original picture is downloaded once and kept. That way a card made again is
built from the real frame, never from an earlier card.

## Download

Get `FlashTitleCards-Setup-x.y.z.exe` from the
[latest release](https://github.com/planetpannett/flash-title-cards/releases/latest) and run it.
It installs for your Windows user only, with no admin prompt. ImageMagick comes with it, so
there's nothing else to install. **About → Check for updates** finds and installs newer
versions.

## Building

Run `build.bat`. The first time, it installs Rust and the Visual Studio C++ build tools if
they're missing, then downloads the portable ImageMagick 6. It makes:

* `dist\FlashTitleCards-Setup-<version>.exe`: the installer, as one file
* `dist\app\`: the app folder it installs (`FlashTitleCards.exe`, `magick\` with ImageMagick 6, `assets\`)

GitHub Actions does the same build on every push (see `.github/workflows/build.yml`). It also
makes one card of every style as a test, and attaches the installer to tagged releases.

The card engine can be built and tested on any system. On Linux it uses the system's
ImageMagick:

```
cargo test --lib
cargo run --example render_all -- card-assets card-assets/sample.jpg logo.png /tmp/cards
```

To check the card styles against TitleCardMaker itself, run `tools/parity/check.sh` with
`TCM_DIR` set to an unpacked TitleCardMaker 2.16.1. TitleCardMaker and the Rust port each build
the ImageMagick commands for 531 cases, and every command has to match. `tools/parity/title_check.py`
does the same for title line splitting.

## How it's put together

| Folder | What's in it |
| --- | --- |
| `src/cards/` | The 34 card styles ported from TitleCardMaker's `app/cards`, and Flash Title Cards' own 9 in `types/flash.rs` |
| `src/pipeline.rs` | Turns an episode and its style options into a card (title splitting, text formats, case) |
| `src/magick.rs` | Runs ImageMagick and measures text |
| `src/clients/` | Plex, Sonarr and TMDB |
| `src/engine.rs` | Refreshing the library, getting source pictures, making and uploading cards |
| `src/background.rs` | The tray icon and the nightly and hourly schedule |
| `src/ui/` | The window |
| `src/setup/` | The setup wizard and uninstaller |
| `card-assets/` | TitleCardMaker's fonts, masks and textures |
| `tools/parity/` | The check against TitleCardMaker |

## Credits and licence

* Card designs, fonts and artwork come from **TitleCardMaker** by Collin Heist and its
  contributors (GPL-3.0). Each style's creators are shown on the Card styles page.
* Pictures are drawn with **ImageMagick 6** (ImageMagick License), which comes with the app.
* Flash Title Cards is licensed under the GPL-3.0, the same as TitleCardMaker. See `LICENSE`.
