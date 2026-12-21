# Flash Title Cards

<p align="center"><img src="logo.png" alt="Flash Title Cards logo" width="128"></p>

Makes title cards for the episodes on your Plex server and uploads them. A title card is the
picture Plex shows for each episode. Flash Title Cards is a Windows desktop rebuild of
[TitleCardMaker](https://github.com/CollinHeist/TitleCardMaker), written in Rust. It has all 34
of TitleCardMaker's card styles, and the cards come out the same because they're drawn by
ImageMagick with the same instructions. It also has 37 styles of its own: Cinema, Split Panel,
Glass Pill, Neon, VHS, Big Number, Corner Title, Logo Magazine, Spelled Out, Kicker,
Wide Spaced, Mixed Serif, Typewriter, Field Report, Framed Strip, Speed Italic, Bracketed,
Highlighter, Stacked, Distressed, Ember, Spaced Stack, Paper Frame, Metallic, Accent Word,
Sticker, Worn Stamp, Slab Serif, Simple Bold, Circle Window, Lowercase Hand, Red Grit, Symbol
Tag, Soft Lowercase, Sticker Cut, Film Still and Bold Fade – and it can make a design from a Photoshop file or bring in cards you
already have.

<p align="center">
  <img src="docs/screenshots/library.png" alt="Flash Title Cards library: a series with gradient titles and a Continue banner for its new episode" width="860">
</p>

## Core features

* **71 card styles** – all of TitleCardMaker's, drawn the same way, plus 37 of its own,
  including **Sticker Cut** (the characters cut out of the frame, run on your graphics card).
* **Your whole Plex library** – see every series and episode with its card's status, make the
  missing cards, make them again, upload them, or undo them and get Plex's own pictures back.
* **Cards that look right on every episode** – titles fit the card, can be the **same size
  across a series**, and go in the **clearest spot** of each picture, off people's faces.
* **Make it yours** – fonts, colours and **gradient** titles, and a **style editor** to drag
  each piece of text where you want it, for the whole series or **just one card**.
* **Every series keeps its design** – new episodes are made exactly like the rest of the
  series (style, font, colours, size and layout), and any series' design can be loaded back
  into Card styles to tweak or use on another show.
* **Bring your own** – import cards you already have, or **pictures to put a style on**, or a
  card already on Plex, and make a design from a **Photoshop file**.
* **Hands-off** – a tray app checks Plex for new episodes and makes their cards for the shows
  you've started, and every remake can be undone.

<p align="center">
  <img src="docs/screenshots/example-cards.jpg" alt="Example cards: Sticker Cut on anime and live action, gradient titles in the clearest spot, Bold Fade and Film Still" width="860">
</p>

## What it does

### Library

Your Plex shows, with how many cards each one has. Pick a show and a season to see its
cards: **Uploaded**, **Created**, **Missing**, **Out of date** or **Waiting for title**.
Episodes with no card yet show the picture Plex has now.

* **All / TV Shows / Anime** – one Plex library at a time, and **Any / With cards / Missing /
  No cards yet** to see the series you've done, the ones you've started but not finished, or
  the ones you haven't. Both are remembered.
* **Waiting for title** – an episode Plex calls TBA, TBD or "Episode 4" gets no card until
  Plex has its real name; then the card is made (or remade) on the next run. (Settings →
  Wait for a real title.)
* **Create missing cards** and **Upload all to Plex** work on one series. **⟳ Refresh this
  series** asks Plex for just that series – new episodes and changed titles – in a second or
  two; a card whose title changed shows as out of date.
* **Pick several cards**: the tick in a card's corner (or Ctrl+click, Shift+click for a run,
  **Select season**, Ctrl+A for the whole series, Esc to clear). A bar shows what you can do
  to just those: **Make again**, **Apply a style…** or a **saved design** (only the ticked
  episodes change), **Redo on a side**, **Upload**, **Reset** or **Undo** – through the queue.

<p align="center">
  <img src="docs/screenshots/multi-select.png" alt="Three episodes ticked, with the bar of what to do to them" width="860">
</p>

* **Import cards** – right-click a series → **Import cards from a folder…** or **a .zip…** (or
  drop one on the window). Each picture goes to its episode by its name – S01E02, s1e2, 1x02,
  "Season 1 / Episode 2", or "Episode 02" in a "Season 01" folder – and you see what matched
  before anything changes. **These are: Finished cards** brings them in as cards – they can go
  up to Plex straight away, and be kept so made cards never replace them, and show an
  **Imported** tag. **Pictures to put a style on** keeps each one as its episode's picture and
  makes the card on it, in the series' style or one you pick.

<p align="center">
  <img src="docs/screenshots/import.png" alt="Import: each file matched to its episode by its name, brought in as pictures to put the series' style on" width="860">
</p>
* **Continue** – a series remembers the style you gave it. When Plex has new episodes, the
  series shows how many, and **Continue** makes just their cards. **Continue all** does every
  series in the library you're looking at.
* Fast with big libraries (tested with 950 series). The window stays quick while cards are
  being made: the library and the card statuses are worked out in the background.

### Queue

Right-click a series or a card and choose **Add to queue** – make the missing cards, make
every card again, one season, or upload everything to Plex. Jobs run one after another while
you keep working, and the queue is kept if you close the app. **Queue** (bottom right) shows
what's waiting: move jobs **Sooner** or **Later**, remove them, or pause the queue.

Settings → **Cards made at the same time** is how many cards are drawn side by side; the
computer's cores are shared between them, and uploads to Plex go on their own so they never
hold card-making up.

<p align="center">
  <img src="docs/screenshots/queue.png" alt="The queue window with a job done" width="860">
</p>

<p align="center">
  <img src="docs/screenshots/menu.png" alt="Right-click a card: its design, and the Design menu to copy, save or use a saved design" width="860">
</p>

**Right-click a card or a series** to make a card again, upload it, open it or show it in
its folder. The top of the menu shows the card's **design** – its name, what it is, and every
series it's used on – and:

* **Copy card design…** – the card's pieces are found for you. Click them on the card (or tick
  them) to choose what to copy: the title text, the season and episode text, a box or bar,
  or everything (the style itself). Text only is picked to begin with. Give it a name to keep
  it as a **saved design**.
* **Paste design** / **Use a saved design** – put it on another series. Text only on a
  different style takes the font, colours, size, shadow and outline across.
* A series keeps **its own copy** of its design, so editing the style elsewhere never changes
  it, and **Put this series' design back** returns it in one click.
* **Redo on another side** – makes the card again with its writing (and any boxes with it)
  on the left, right, top or bottom, just for that episode. **As the series has it** puts it
  back.
* **Save this design…** – saves the card's design under a name, ready for **Use a saved
  design** on other series.
* **Reset this card** – gets the episode's title from Plex again and makes the card again –
  for a card made while the title was "TBA". **Undo this card** deletes the card and puts back
  the picture Plex had before.
* **Edit style…** – opens the style on that episode's picture. Changes go to **This card only**
  (the card is marked "Own layout"; **Back to the style's layout** undoes it) or **The whole
  series** (saved as the series' design).
* **Picture → Use the imported picture / Use the picture on Plex now** – draws the card's style
  on the picture you imported, or on whatever Plex shows for the episode now (a card uploaded
  elsewhere too). Ticked cards have **Make all on the pictures on Plex now**, and a series with
  imported cards has **Style imported**. Importing has **These are: Pictures to put a style on**,
  which makes the cards on the pictures you import.
* **Put the old card back** – the card before the last remake is kept ("Old kept"), so a remake
  you don't like can be undone.
* **Same title size on every episode** (series settings) – Match makes every title the size of
  the series' longest one, or choose a size.
* **Undo this series** – undoes every card in the series (putting back Plex's own pictures)
  and forgets its style, so it's back to how it was before.
* **Get clean pictures and remake cards** – for cards drawn on top of older title cards:
  downloads Plex's own frames again and remakes the series.
* **Copy and paste the whole style** – the style and all its settings, also as text to keep or
  share.

<p align="center">
  <img src="docs/screenshots/card-menu.png" alt="Right-click a card: Make this card again, Edit style, Redo on another side, Picture, Upload, Design" width="860">
</p>

<p align="center">
  <img src="docs/screenshots/picture-menu.png" alt="The Picture menu: make again on the same or a fresh picture, use the imported picture or the picture on Plex now" width="860">
</p>

<p align="center">
  <img src="docs/screenshots/series-menu.png" alt="Right-click a series: Use this design in Card styles, its design, import cards, queue the whole series and Undo this series" width="860">
</p>

<p align="center">
  <img src="docs/screenshots/designs.png" alt="Copy card design: the title and the season and episode text picked on the card" width="860">
</p>

### Card styles

All 71 styles, each with an example on its own picture so you can tell them apart. Preview a style on one of your own episodes and
change its font, colours, sizes, season and episode text and the style's own options. Every
colour has a **colour picker** with a hex box, and the title's **Font colour** can be a
**gradient**: a second colour and a direction (down, across or diagonal), blending across the
title itself on any style, with presets (Sunset, Ocean, Gold, Dusk) and your own saved ones. The
season and episode text can have a gradient too, or match the title. Then set it as the default, or apply it to some
of your series.

Each series keeps the design its cards were made with, so changing a style here doesn't change
series you've already done: new episodes still match their other cards. **Apply to series…**
puts the change on the series you pick. The series' header shows its design (click it for the
whole list), and right-clicking a series → **Use this design in Card styles** loads it here as
the default, to change it a little or use it on another series.

<p align="center">
  <img src="docs/screenshots/series-design.png" alt="A series' design: its style, title colour and size, and gradient, shown from the Design button in its header" width="860">
</p>

<p align="center">
  <img src="docs/screenshots/use-design.png" alt="Card styles with a series' design loaded: Loaded from Northern Lights, then Apply to series to use it there or on other series" width="860">
</p>

* **Sticker Cut** – the episode's characters are cut out of the picture and given a thick
  outline and a soft shadow, over the rest of the picture blurred and darkened, with a heavy
  title in the clearest spot beside them, always kept off them. It works on anime and live
  action: a cut-out model for each (isnet-anime and u2net_human_seg, about 170 MB each) runs on
  your PC and downloads the first time it's needed; Auto picks by the Plex library. Outline (with a thickness slider and colour), shadow, darken, background blur and text
  shadow each switch on and off; cut out the main character(s) or everyone. A frame with nobody
  clear in it gets the darkened picture with the title in the middle. The title stays one size
  on every card and goes in the clearest of the places ticked for it, off the characters. If a
  cut-out comes out wrong, fix it by hand in the style editor's **Cut-out** tab. **Check
  cut-outs** on the series shows every episode's cut-out in a grid, flagging the ones that need a
  look. The cut-outs run on your **graphics card** (or the processor – Settings → Image engine).
* **Text position** – every style has **Across: Left / Middle / Right** and **Up/down: Top /
  Middle / Bottom**, chosen separately (Right keeps the height it was), or **Style default**.
  The writing and the boxes with it are moved together; shadows and glows go with them.
* **Titles that fit** – a title takes at most the **text area** (Settings → Text, 30–40% of the
  card's width, 35% to start). Too wide, its last words drop onto the next line, and only then
  does it get smaller; it never goes off the card. With **Long words may go past the text area** on, a word wider
  than the text area runs past it (up to the card's edge) instead of the title getting smaller. Short titles grow a little. Each style is
  measured once for this (the app comes with all of them measured).
* **Put the title in a clear spot** – each card looks at its own picture and puts the writing
  in the quietest of the places you've ticked on a 9-box card, keeping off people first, and the fade
  follows it. On a busy picture the fade behind the text is turned up. A card you've moved or
  redone on another side keeps its place. On for a style here, or for everything in Settings.
* **Reset to default** next to **Save changes** puts every option, position and effect back
  (it asks first, and **Undo reset** brings your changes back).
* **Effects** – anything with a blur, glow, shadow, fade, darkening or tint has a switch to
  turn it off, a slider and number to make it stronger or weaker, and its colour (for a fade,
  the fade colour and which side it comes from).

<p align="center">
  <img src="docs/screenshots/position.png" alt="Text position in two rows, and Put the title in a clear spot, on the Card styles page" width="860">
</p>

* **Fonts** – a drop-down of every font installed in Windows, each shown in its own lettering,
  with a search box; it opens about 14 rows tall. **Choose a file…** is there for fonts that aren't installed. The style
  editor uses the same list.

<p align="center">
  <img src="docs/screenshots/fonts.png" alt="The font drop-down, with each font shown in its own lettering" width="860">
</p>

* **Shapes** – the Shape style's shape (and Glass Pill's badge and Framed Strip's frame) is
  picked from 20 shapes with a picture of each: circle, diamond, square, rounded square, up
  and down triangles, pentagon, hexagon, octagon, star, starburst, heart, wiggly circle, cloud,
  moon, shield, lightning, speech bubble, witch hat and Christmas tree – or Random – and 16
  line symbols: sword, game controller, basketball, gun, car, American football, football,
  star, heart, lightning, skull, crown, music, film, flame and rocket. Symbol Tag's symbol
  (between "[ S02" and "E13 ]") is picked from the same symbols.

<p align="center">
  <img src="docs/screenshots/shapes.png" alt="The shape picker on the Shape style" width="860">
</p>

<p align="center">
  <img src="docs/screenshots/examples.png" alt="Card styles page: each style's example on its own picture" width="860">
</p>

<p align="center">
  <img src="docs/screenshots/styles.png" alt="Card styles page with the colour picker open" width="860">
</p>

<p align="center">
  <img src="docs/screenshots/gradient.png" alt="A gradient title: From and To colours, the direction, presets, and the season and episode text the same as the title" width="860">
</p>

**Apply to series…** picks series (filtered by library), can **remember the style for new
episodes**, and can make the missing cards straight away.

<p align="center">
  <img src="docs/screenshots/apply.png" alt="Apply a style to series, with remember for new episodes and make the missing cards now" width="860">
</p>

**Import PSD…** makes a design from a Photoshop file (made at 16:9). Each layer is listed and
you choose what it becomes: the episode picture, a picture kept on every card, the title, the
season and episode text, the show's logo, or left out – a guess is made for you. The title and
the season text go where those layers are, as big as they are, in the font and colour you
choose (the fonts the PSD uses are picked when they're installed). It's saved as a design for
**Use a saved design**.

<p align="center">
  <img src="docs/screenshots/psd.png" alt="Import PSD: the layers of a Photoshop file with what each one becomes" width="860">
</p>

### Style editor

Press **Move text…** on a style to open it, or right-click a card and choose **Edit style…** to
open that card's style on its own episode's picture (with **Save and remake this card** beside
Save).

* Each **line of the title**, the **season text** and the **episode text** are pieces of their
  own, as are the boxes, bars and lines the style draws. Drag them; drag a corner (or use the
  Size slider) to resize.
* **Pick several**: drag a box round them on an empty spot, or Shift-click. They move and
  resize together, and **Line up Left / Centre / Right** lines them up.
* Change the **font** and **colour** of what's picked – one piece or several at once (it shows
  "Mixed" when they differ).
* **The title's box**: pick the title and drag its **side handles** to make its box narrower
  or wider – the words wrap onto more or fewer lines. The corner handles make it bigger or
  smaller. **Across**, **Up/down** and **Box width** can be typed in too, and **If it doesn't
  fit the box** chooses next line then smaller, smaller only, or let it run.
* **Show clear spots** draws the busy parts of the picture in red, people it found in blue, and the
  place Put the title in a clear spot would choose in green, with the 9-box picker beside it.
* **Undo** and **Redo** at the top (Ctrl+Z and Ctrl+Y).
* Text **snaps to the centre lines**, and can be **locked** to them. **Centre across** and
  **Centre up/down** do it in one click.
* A box **follows the text** it sits around (or choose **Moves on its own**). Shadows, glows
  and outlines move with their text. Any shape can be left out.
* **Redraw automatically** off: you see a quick preview, and the card is drawn for real when
  you press **Redraw**. Resized pieces are measured afterwards and put right if a style drew
  them a different size.
* **Cut-out** (Sticker Cut): fix the characters cut out of an episode's picture. Paint them in
  or out (a rough stroke snaps to their edges), drag a box round someone it missed so it looks
  again just there, or click a character to keep or drop them; **Back to automatic** and **No
  cut-out** too. Step through the series' episodes with the arrows. The fix is kept for that
  episode's picture.
* **Save changes** saves the edits with the style (every series using it gets them).
  **Reset … to its default** puts the style back to how it came.

<p align="center">
  <img src="docs/screenshots/editor-spots.png" alt="Style editor: the title picked with its side handles, and Show clear spots on" width="860">
</p>

<p align="center">
  <img src="docs/screenshots/editor.png" alt="Style editor: the title and the season and episode text picked together with a box drawn round them" width="860">
</p>

<p align="center">
  <img src="docs/screenshots/card-only.png" alt="Edit style on one card: changes go to This card only, with the episode arrows and Save and remake this card" width="860">
</p>

<p align="center">
  <img src="docs/screenshots/cutout-edit.png" alt="The Cut-out tab: the characters cut out of the picture, with Add, Remove, Box round a character and Keep or drop" width="860">
</p>

<p align="center">
  <img src="docs/screenshots/check-cutouts.png" alt="Check cut-outs: every episode's cut-out in a grid, with the ones where nobody was found flagged" width="860">
</p>

### Settings and automation

* Plex (choose which libraries), plus Sonarr if you only want the series it's monitoring
* Episode pictures: Plex's own frame or a TMDB still first. Pictures are downloaded once and
  kept, so a card made again is built from the real frame, never from an earlier card
* The cards folder, card size and file format, and blur or greyscale for episodes you haven't
  watched yet
* **Automation**: a small system tray part checks Plex for new episodes every so many minutes
  or hours (or **Check now**). **Create new cards for newly detected episodes** makes their
  cards – only for shows that already have title cards made with a card style, so a new show
  is left alone until you start it. It can upload them to Plex once created and start in the
  system tray when you log in
* **Plex uploads**: send cards as saved or always as JPEG, and if Plex turns a card down, try
  again as a smaller JPEG
* **Cards**: keep the previous card when remaking, so **Put the old card back** can undo it
* **Text**: fit titles to the card and the text area (30–40%), let long words go past it, and
  Put the title in a clear spot for everything
* **Image engine**: how many cards are made at once, and whether Sticker Cut's cut-outs run on
  the **graphics card** or the **processor**
* ImageMagick comes with the app, so there's nothing else to install

<p align="center">
  <img src="docs/screenshots/settings-text.png" alt="Settings: Automation and the Text section with the text area and Put the title in a clear spot" width="860">
</p>

<p align="center">
  <img src="docs/screenshots/settings-automation.png" alt="Settings: Automation, and the image engine with cut-outs on the graphics card or the processor" width="860">
</p>

<p align="center">
  <img src="docs/screenshots/settings.png" alt="Settings for Plex, Sonarr, episode pictures and cards" width="860">
</p>

## All 71 styles

TitleCardMaker's 34 and Flash Title Cards' own 37, each on its own picture:

<p align="center">
  <img src="docs/screenshots/styles-grid.jpg" alt="Every card style" width="900">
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
| `src/cards/` | The 34 card styles ported from TitleCardMaker's `app/cards`, and Flash Title Cards' own 34 in `types/flash.rs`, `flash2.rs`, `flash3.rs` and `flash4.rs` |
| `src/pipeline.rs` | Turns an episode and its style options into a card (title splitting, text formats, case) |
| `src/magick.rs` | Runs ImageMagick and measures text |
| `src/clients/` | Plex, Sonarr and TMDB |
| `src/engine.rs` | Refreshing the library, getting source pictures, making and uploading cards |
| `src/background.rs` | The tray icon and the checks for new episodes |
| `src/ui/` | The window |
| `src/setup/` | The setup wizard and uninstaller |
| `card-assets/` | TitleCardMaker's fonts, masks and textures |
| `tools/parity/` | The check against TitleCardMaker |

## Credits and licence

* Card designs, fonts and artwork come from **TitleCardMaker** by Collin Heist and its
  contributors (GPL-3.0). Each style's creators are shown on the Card styles page.
* Pictures are drawn with **ImageMagick 6** (ImageMagick License), which comes with the app.
* Flash Title Cards is licensed under the GPL-3.0, the same as TitleCardMaker. See `LICENSE`.
