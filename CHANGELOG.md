## Flash Title Cards 1.7.1

 - **Your settings can't be wiped by one bad read.** If the settings file is locked or damaged when the app starts, it's no longer replaced with empty settings. A second copy is kept, and Setup is just as careful.
 - **A failed redraw keeps the old card.** A new card is drawn first and checked, and only then replaces the one in your cards folder.
 - **Your Plex token, Sonarr key and TMDB key are now saved encrypted** with your Windows account. Existing ones are encrypted the next time settings are saved. If you go back to an earlier version, you'll need to enter them again.
 - A downloaded update must match the checksum GitHub lists for it.
 - Updated the library that reads .zip files.

## Flash Title Cards 1.7.0

 - Each series keeps its whole design: the style, font, colours (gradient included), sizes,
   spacing, text position and everything else it was made with. Continue and new episodes are
   made with that design, so they match the series' other cards, whatever you change on Card
   styles afterwards. Series that already have cards are given the design they were made with
   the first time this version opens
 - Changing a style on Card styles no longer changes series that already have cards. To put a
   change on a series, use Apply to series… or a card's Edit style…
 - A series' header shows its design ("Design: Standard · #FFB347 to #FF3D7F · 150%"): click it
   to see the whole list
 - Right-click a series → **Use this design in Card styles**: loads that series' design as the
   default on Card styles, to change it a little or use it on another series. Apply to series…
   then starts with that series ticked
 - A card's Edit style… now changes **This card only** or **The whole series** (it was The whole
   style). Saving The whole series saves it as the series' design
 - Pasting a copied design onto a series keeps it as that series' own design
 - Quicker cards:
   - Put the title in a clear spot works out where the writing is with fewer drawings, all at
     once (about 2–3 times quicker per card)
   - Gradient titles: the two drawings it needs are made at the same time
   - Film Still: its paper background is made once and kept, not on every card
   - Sticker Cut: the outline round the characters is worked out once, not twice
   - Short ImageMagick jobs (measuring text) finish without waiting
 - Card styles: the Reset to default question no longer covers the settings above it
 - Gradient titles: with Put the title in a clear spot (or text moved in the style editor), the
   season and episode text stayed where the style draws it while the title moved. Styles that
   draw the season and the episode text side by side (Standard and others) now move them with
   the title, each keeping its colour
 - A short title that's also a word of the season or episode text ("One" with "Season One", "Two"
   with "Episode Two") was moved twice with Put the title in a clear spot or a moved title, so it
   could end up off the card (seen on Film Still)

## Flash Title Cards 1.6.2

 - Gradient title colour: on Card styles, Font colour is Solid or Gradient. Gradient adds a second
   colour and a direction (Down, Across or Diagonal), with Swap. The blend runs across the title
   itself, so a short title shows both colours, and it works on every style: the title is drawn
   as usual, then its letters filled with the gradient. The season and episode text keep their
   own colour
 - Settings → Text: Long words may go past the text area. Off (as before), a word wider than the
   text area makes the whole title smaller. On, the text area still decides where titles wrap,
   but a long word may run past it, up to the card's edge, so the title keeps its size
 - Same title size on every episode: in a series' settings, Match makes every card's title the
   size of the series' longest one (the library shows "Title size: matched"), or pick a size
   yourself. Off, as before, each title is as big as it fits
 - Move text on just one card: a card's Edit style… opens with **This card only** (or The whole
   style). A card moved on its own is marked "Own layout" and keeps its place when the style
   changes; Back to the style's layout puts it back. The ◀ ▶ arrows step through the episodes
 - Check cut-outs (Sticker Cut series): every episode's cut-out in a grid, flagged when nobody was
   found, it covers the whole picture, or it was fixed by hand. Click one to fix it
 - Settings → Image engine: Cut-outs run on the **Graphics card** (DirectML – far quicker) or the
   **Processor**. If the graphics card can't be used it falls back to the processor by itself,
   and the line under it says which one was used
 - Settings → Plex: send cards As saved or Always JPEG, and if Plex turns a card down, try again
   as a smaller JPEG (on by default)
 - Undo a remake: the card before a remake is kept (marked "Old kept"); Put the old card back
   swaps it back, and sends it to Plex again if it was there. Settings → Cards turns this off and
   clears the old cards
 - Gradient presets (Sunset, Ocean, Gold, Dusk) and + Save this one for your own; the season and
   episode text can be Solid, Gradient or Same as title
 - Put a card style on imported pictures. Import has a new choice, **These are: Finished cards** (as
   before) or **Pictures to put a style on**: each picture becomes its episode's picture and the
   card is made on it, in the series' style or one you pick. A card's Picture menu has **Use the
   imported picture** and **Use the picture on Plex now** (whatever Plex shows, even a picture
   uploaded outside the app). Ticked cards have **Make all on the pictures on Plex now**, and a
   series with imported cards has **Style imported** (also on its right-click menu). The picture
   is kept, so later cards use it too; Put the old card back brings the imported card back.
   A card the app made and uploaded keeps its own picture, so a title isn't drawn on a title
 - Bold Fade: with Put the title in a clear spot (or a moved title), the title stayed where it was
   while the season text moved – a title with a long word broken by a hyphen wasn't recognised.
   Bold Fade's titles are also measured with their hyphens now, so they keep their size
 - Settings → Automation, reworded and reworked:
   - **Create new cards for newly detected episodes** – only for shows that already have title
     cards made with a card style. A show you've never started (a new one on Plex included) is
     left alone until you make its cards; before, it got cards in the default style. Off, a
     check only brings your shows up to date
   - **Check for new episodes every** [number] [mins / hours], with **Check now** (checks are at
     least 5 minutes apart)
   - **Upload to Plex once created automatically**, **Wait for real title**, **Start in system
     tray upon login**
   - The nightly "Create missing cards every night" run is gone
 - The series header's buttons wrap onto a second line in a narrow window instead of pushing the
   page sideways

## Flash Title Cards 1.6.1

 - Sticker Cut finds anime characters far better: the picture goes into the anime cut-out model
   the way it was made to be used (as imgutils does). If the model chosen finds nobody, the other
   one has a look. The title's clear spot is worked out from the title as it's really drawn, and
   keeps off the white outline too.
 - Fix the cut-out by hand (Sticker Cut): in Move text, switch to **Cut-out** to paint characters
   in or out (snapping to their edges), draw a box round someone it missed so it looks again just
   there, or click a character to keep or drop them. Back to automatic and No cut-out are there
   too. Step through the series' episodes with the arrows or the episode list. The fix is kept
   for that episode's picture. A card's right-click menu has Edit style…, which opens its style
   on that episode's picture (with the Cut-out tab when the style is Sticker Cut). Opened from a card, the editor
   has Save and remake this card as well as Save.
 - Sticker Cut keeps the title one size on every card; only where it goes changes.
 - Film Still titles are the same size wherever they go: it was measured as centred, so a title
   put on the left was given almost no room and drawn far smaller. Long titles wrap onto up to 4
   lines instead of shrinking.
 - Big PNG cards (Film Still's grain makes them several times bigger) are sent to Plex as a
   high-quality JPEG, as Plex could answer 500 to them. The card in your folder stays PNG.
 - Sticker Cut's outline goes round the outside of the characters only (no white rings round
   holes inside them), and small holes inside a character (the inside of a cup) are filled.
 - 3 new styles (71 in all): **Sticker Cut** (the characters cut out with a thick outline and a
   soft shadow, the title in the clearest spot beside them – made for anime; its cut-out model,
   about 170 MB, downloads the first time it's used), **Film Still** (the picture in an old
   cream paper frame, warm and grainy, with a big cream title and SEASON ONE · EPISODE EIGHT
   above) and **Bold Fade** (a dark fade with a big heavy title, long words broken with a
   hyphen, and a tiny SEASON ONE · EPISODE ONE above)
 - Sticker Cut's outline, shadow, darken, background blur and text shadow each have an on/off
   switch and a slider; the outline has a thickness slider and its own colour
 - Sticker Cut works on live action too: a cut-out model for real people as well as the anime one.
   Cut-out Model: Auto (anime for an anime library, people for the rest), Anime or People. Each
   model downloads the first time it's needed
 - Sticker Cut leaves out a cut-out the model isn't sure of (a dark or tiny picture) rather than
   cutting out the background. On close-ups the title keeps off faces first (going over a
   shoulder or the chest if it must). The title is kept off the characters it cuts out, in the
   places ticked for Put the title in a clear spot, starts bigger, and stays on the card
 - A compact right-click menu for cards: 9 short rows in place of 20 tall ones, with Picture,
   Design and More side menus ("Add to queue" is in it once). The series list's menu is compact
   too
 - Picture: make a card again on the picture it already has, or on a fresh one downloaded again
   (from Plex or as a TMDB still). If no fresh picture can be had, the old one is used and the
   log says so
 - Settings → Episode pictures: "When a card is made again" – use the picture it already has, or
   get a fresh picture from online each time. The selection bar's Make again offers both
 - Letter spacing works on every style (most of our own styles ignored it)
 - Line spacing works like Font size and Letter spacing: 1.0 is the style's own, lower brings
   the title's lines closer (0.6 = snug), higher spreads them out (1.5 = a clear gap). The title's
   edge next to the season and episode text stays where it is, so that gap doesn't change. It
   used to be in pixels, so small numbers did nothing you could see
 - A series keeps the style and settings (font, size, spacing, colours…) its cards were made
   with, so Continue makes new episodes' cards to match, even if the default style changes.
   Changes you save to that style still reach it
 - Changes saved to a style now reach series given their own copy of it (Apply to series),
   except settings a series has changed for itself
 - No pause the first time Card styles opens: the style pictures load in the background when
   the app starts. Card pictures are checked on disk less often

## Flash Title Cards 1.6.0

 - 3 new styles: Red Grit, Symbol Tag (with 17 symbols to choose from) and Soft Lowercase
   (68 in all). The symbols can also be used on the Shape style and as Ember's icon
 - Titles fit the card: at most the text area (Settings → Text, 30–40% of the card's width).
   A line too wide drops its last words onto the next line, then gets smaller; titles never go
   off the card, and short ones grow a little. Line spacing now grows and shrinks with the text
 - Put the title in a clear spot: each card puts its writing where its picture is quietest,
   keeping off people first (real or drawn, found by a small person finder that runs on your PC).
   Click the boxes of a little 9-box card to pick which places it may use – it never uses any
   other. On Card styles the switch and places are saved as soon as you click, and the preview
   goes where a card would. The fade follows the title; on a busy picture the style's own fade is
   turned up, but a fade you've set yourself (or switched off) is always kept
 - Text position in two rows: Across (Left / Middle / Right) and Up/down (Top / Middle /
   Bottom), so Right keeps its height. Redo on another side has all 9 places
 - Style editor: drag the title's side handles to make its box narrower or wider (the words
   wrap); Across, Up/down and Box width as numbers; If it doesn't fit the box; Show clear spots
 - Reset to default next to Save changes on Card styles (with Undo reset)
 - Library: tick several cards (and Select season, Ctrl+A, Esc) and Make again, Apply a style,
   Use a saved design, Redo on a side, Upload, Reset or Undo just those. A ticked card's
   right-click menu has the same
 - Refresh this series: new episodes and changed titles from Plex for one series
 - Import cards from a folder or .zip, matched to episodes by their names (S01E02, 1x02,
   Season 1/Episode 2…), with upload, keep and make-the-rest choices
 - The "Part done" filter is called Missing
 - The font list opens taller
 - Spaced Stack shows the episode title
 - Stacked's example has a new picture
 - Fixed: series counts could stay out of date after cards were made, until the window was
   used again
 - Fixed: moving the writing left or right no longer changes its size
 - Show clear spots in the editor marks the people it found in blue and has the 9-box picker
 - Fixed: a style's shadow drawn on a see-through card moved when the title was resized

## Flash Title Cards 1.5.0

 - 11 new styles: Ember, Spaced Stack, Paper Frame, Metallic, Accent Word, Sticker, Worn Stamp,
   Slab Serif, Simple Bold, Circle Window and Lowercase Hand (65 in all)
 - Every style's example is on its own picture, and all of them now show on the Card styles
   page (the newer ones were grey boxes)
 - Text position on every style: Style default, Left, Right, Top or Bottom. The writing and the
   boxes with it move together
 - Effects: blur, glow, shadow, fade, darkening and tint can be switched off or made stronger
   or weaker, with their colour (fades: the colour and the side)
 - Queue: add jobs from the series and card menus (missing cards, every card again, a season,
   upload all); reorder, remove or pause them. It's kept if you close the app
 - Right-click a card: Redo on another side (left, right, top or bottom, for that episode) and
   Save this design…
 - Right-click a series: Undo this series – undoes every card and forgets its style
 - Cards made at the same time now share the computer's cores between them, and uploads to
   Plex go on their own; ImageMagick runs at lower priority
 - The window stays quick while cards are made: the library and card statuses are worked out
   in the background
 - Snapshot is gone; series that used it now use Corner Title

## Flash Title Cards 1.4.0

 - 12 new styles: Spelled Out, Kicker, Wide Spaced, Mixed Serif, Typewriter, Field Report,
   Framed Strip, Speed Italic, Bracketed, Highlighter, Stacked and Distressed (55 in all)
 - Import PSD… (Card styles): make a design from a Photoshop file. Choose what each layer
   becomes – the episode picture, a picture kept on every card, the title, the season and
   episode text, the show's logo, or left out – and it's saved as a design
 - Fonts: a drop-down of every font installed in Windows, shown in its own lettering, with a
   search box, on the Card styles page and in the style editor
 - Shapes: the Shape style's shape is picked from 20 shapes with a picture of each (heart,
   witch hat, wiggly circle, star, cloud, moon, Christmas tree and more). Glass Pill's badge
   and Framed Strip's frame can be any of them too
 - Library: Part done – series with some cards made but not all
 - Right-click a card: Reset this card (gets the title from Plex again and remakes it) and
   Undo this card (deletes it and puts back Plex's own picture)
 - Wait for a real title (Settings, on by default): episodes Plex calls TBA, TBD or "Episode 4"
   get no card until the real title comes, and show Waiting for title

## Flash Title Cards 1.3.0

 - Card designs. Right-click a card: the menu shows the design it uses, what it is and every
   series it's used on. **Copy card design…** finds the card's pieces for you – click them on
   the card (or tick them) to choose what to copy: the title text, the season and episode
   text, a box or bar, or everything. Text only is picked to begin with. Give it a name to
   keep it as a saved design (listed on the Card styles page)
 - **Paste design** and **Use a saved design** put it on another series. Text only on a
   different style takes the font, colours, size, shadow and outline across
 - A series keeps its own copy of its design, so editing the style elsewhere never changes it;
   **Put this series' design back** returns it in one click
 - Style editor: each line of the title, the season text and the episode text are pieces of
   their own. Drag a box round pieces (or Shift-click) to pick several; they move and resize
   together, and Line up Left / Centre / Right lines them up
 - Style editor: change the font and colour of one piece or several at once
 - Style editor: Undo and Redo at the top, with Ctrl+Z and Ctrl+Y
 - The whole-style copy and paste (also as text) is under "Copy and paste the whole style"

## Flash Title Cards 1.2.1

 - Much faster with big libraries: card statuses and series counts are worked out once (and
   again when something changes), not for every episode many times a second, and only the
   series on screen are drawn
 - Episode pictures come from Plex's own frame (or TMDB), never a picture uploaded to the
   episode – an older title card from another app would end up under the new one. Right-click
   a series: Get clean pictures and remake cards fixes cards already made that way
 - Style editor: Cascade's faded copies of the title move with it
 - The colour picker stays inside the window

## Flash Title Cards 1.2.0

 - Cards are remembered properly. The window and the tray part both save the list of cards
   made; if one couldn't read it for a moment while the other was saving, it was taken as
   empty and saved that way, so every card's record was lost. Now a failed read is tried again
   and never saved over, the two parts take turns saving, and a backup copy is kept
 - Cards already in the cards folder that the app has no record of are taken back in when it
   opens and on every refresh. A card Plex already has stays Uploaded even if its file is
   tidied away. The count next to each series includes cards waiting to be remade, with
   "n out of date" under it
 - Library: Any / With cards / No cards yet, to see the series you've done (or not). This
   and the library filter are remembered
 - Style editor: boxes, bars and lines can now be moved, resized or left out, not just the
   text. A box follows the text it sits around (choose "Moves on its own" to unlink it), and
   resizing text resizes its box with it. Drag a corner of the selected piece to resize it,
   or use the Size slider; the season and episode text can be resized too
 - Redraw automatically switch in the editor: off, you see a quick preview of your changes and
   the card is drawn for real when you press Redraw
 - Resized text and boxes are measured after drawing and put right if a style drew them a
   different size or from one side
 - Colour picker: every colour option has a swatch. Click it to pick a colour (see-through
   ones too), type a hex code, or reuse a colour already on the card
 - Right-click a card or a series: Copy card style, then Paste card style on another series.
   Copy card style as text / Paste card style from text… keep or share a style

## Flash Title Cards 1.1.0

 - Style editor: on Card styles, pick a style and press Move text… to drag its title, or its
   season and episode text, around the card. While you drag, the text moves over the picture
   straight away; let go and the card is drawn again for real
 - Text snaps to the centre lines when it gets close, and Lock to the middle line keeps it on
   them. There are also Centre across and Centre up/down buttons, and a title size slider
 - Edits to a style are saved with it (Save changes), and every series using that style gets
   them. Reset … to its default puts a style back to how it came; Put the title back undoes
   just the move
 - If a style can't move a piece of its text a certain way, the editor says so and undoes that move
 - Library filter: when your shows come from more than one Plex library (TV Shows, Anime…), chips
   above the series list show one library at a time, with how many series each has
 - Remembered styles and Continue: Apply to series now asks whether to remember the style for
   new episodes, and whether to make the missing cards straight away. A series with a
   remembered style shows a banner with Continue · n new when Plex has episodes it has no card
   for yet, and Continue all does that for every series in the library you're looking at.
   Continue only makes cards that were never made; it leaves the others alone
 - Changing a series' style no longer copies the style's options into the series: the series
   follows the style, so later edits to the style reach it too
 - Updating the app no longer marks every card as out of date: cards made by 1.0.0 stay as they are

## Flash Title Cards 1.0.0 – first release

Flash Title Cards is a Windows app, written in Rust, that makes title cards for the episodes on
your Plex server and uploads them. It's a rebuild of TitleCardMaker as a desktop app.

 - All 34 TitleCardMaker card styles. Each one runs the same ImageMagick commands as
   TitleCardMaker 2.16.1, so the cards come out the same. This was checked command by command
   against the original for 531 test cases
 - Library: your Plex TV shows with how many cards each one has. For each season it shows the
   cards with their status (Uploaded, Created, Missing, Out of date), plus Create missing
   cards, Upload all to Plex, and a right-click menu (make again, upload, open, show in folder)
 - Card styles: every style with an example. You can preview it on one of your own episodes,
   change its text and style options, set it as the default, or apply it to some series
 - Settings: Plex (with a list of your TV libraries), Sonarr (only monitored series),
   TMDB stills for episodes Plex has no picture for, the cards folder, card size and format,
   blur or greyscale for episodes you haven't watched yet, and the image engine
 - Automation: the system tray part fills in missing cards every night and checks for new
   episodes every hour. It can upload new cards straight away and start with Windows
 - The original episode picture is downloaded once and kept, so a card made again is never
   built on top of an earlier card
 - 9 styles of its own: Cinema, Split Panel, Glass Pill, Neon, VHS, Big Number, Corner Title,
   Logo Magazine and Snapshot, each with its own options
 - Comes with its own ImageMagick 6 (portable, Q16, the version TitleCardMaker's commands are written for), so nothing else needs installing
 - Setup wizard (no admin needed), update check from GitHub, and an About page with credits
