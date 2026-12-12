# Flash Title Cards

<p align="center"><img src="logo.png" alt="Flash Title Cards logo" width="128"></p>

Makes title cards for the episodes on your Plex server and uploads them. A title card is the
picture Plex shows for each episode. Flash Title Cards is a Windows desktop rebuild of
[TitleCardMaker](https://github.com/CollinHeist/TitleCardMaker), written in Rust. It has all 34
of TitleCardMaker's card styles, and the cards come out the same because they're drawn by
ImageMagick with the same instructions. It also has 9 styles of its own: Cinema, Split Panel,
Glass Pill, Neon, VHS, Big Number, Corner Title, Logo Magazine and Snapshot.

<p align="center">
  <img src="docs/screenshots/library.png" alt="Flash Title Cards library with the library filter and a Continue banner for new episodes" width="860">
</p>

## What it does

### Library

Your Plex shows, with how many cards each one has. Pick a show and a season to see its
cards: **Uploaded**, **Created**, **Missing** or **Out of date**. Episodes with no card yet
show the picture Plex has now.

* **All / TV Shows / Anime** – one Plex library at a time, and **Any / With cards / No cards
  yet** to see the series you've done (or not). Both are remembered.
* **Create missing cards** and **Upload all to Plex** work on one series.
* **Continue** – a series remembers the style you gave it. When Plex has new episodes, the
  series shows how many, and **Continue** makes just their cards. **Continue all** does every
  series in the library you're looking at.
* Fast with big libraries (tested with 950 series).

<p align="center">
  <img src="docs/screenshots/menu.png" alt="Right-click menu on a card: make it again, upload, clean pictures, copy and paste the card style" width="860">
</p>

**Right-click a card or a series** to make a card again, upload it, open it or show it in
its folder, and:

* **Copy card style** / **Paste card style** – put one series' look (style, colours, moves)
  on another. **Copy card style as text** keeps or shares it, and **Paste card style from
  text…** brings it back.
* **Get clean pictures and remake cards** – for cards drawn on top of older title cards:
  downloads Plex's own frames again and remakes the series.

### Card styles

All 43 styles, with an example of each. Preview a style on one of your own episodes and
change its font, colours, sizes, season and episode text and the style's own options. Every
colour has a **colour picker** with a hex box. Then set it as the default, or apply it to some
of your series.

<p align="center">
  <img src="docs/screenshots/styles.png" alt="Card styles page with the colour picker open" width="860">
</p>

**Apply to series…** picks series (filtered by library), can **remember the style for new
episodes**, and can make the missing cards straight away.

<p align="center">
  <img src="docs/screenshots/apply.png" alt="Apply a style to series, with remember for new episodes and make the missing cards now" width="860">
</p>

### Style editor

Press **Move text…** on a style to open it.

* Drag the title, the season and episode text, and the boxes, bars and lines the style draws.
  Drag a corner (or use the Size slider) to resize.
* Text **snaps to the centre lines**, and can be **locked** to them. **Centre across** and
  **Centre up/down** do it in one click.
* A box **follows the text** it sits around (or choose **Moves on its own**). Shadows, glows
  and outlines move with their text. Any shape can be left out.
* **Redraw automatically** off: you see a quick preview, and the card is drawn for real when
  you press **Redraw**. Resized pieces are measured afterwards and put right if a style drew
  them a different size.
* **Save changes** saves the edits with the style (every series using it gets them).
  **Reset … to its default** puts the style back to how it came.

<p align="center">
  <img src="docs/screenshots/editor.png" alt="Style editor: the Comic Book title and its box being dragged to the centre of the card" width="860">
</p>

### Settings and automation

* Plex (choose which libraries), plus Sonarr if you only want the series it's monitoring
* Episode pictures: Plex's own frame or a TMDB still first. Pictures are downloaded once and
  kept, so a card made again is built from the real frame, never from an earlier card
* The cards folder, card size and file format, and blur or greyscale for episodes you haven't
  watched yet
* **Automation**: a small system tray part fills in missing cards every night and checks for
  new episodes every hour. It can upload new cards to Plex straight away and start with
  Windows
* ImageMagick comes with the app, so there's nothing else to install

<p align="center">
  <img src="docs/screenshots/settings.png" alt="Settings for Plex, Sonarr, episode pictures, cards, automation and the image engine" width="860">
</p>

## All 43 styles

TitleCardMaker's 34 and Flash Title Cards' own 9, each drawn from the same sample photo:

<p align="center">
  <img src="docs/screenshots/styles-grid.jpg" alt="Every card style drawn from one sample photo" width="900">
</p>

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
