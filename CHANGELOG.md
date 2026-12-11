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
