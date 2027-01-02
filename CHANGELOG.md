# Changelog

## 0.7.6
**Text and menus stay readable on any artwork, and Battle.net no longer reports an error when it signs you out.**

### Improved
- Navigation, tabs, buttons, the controller battery and other text that used to lie directly on the artwork now have a backing or a soft edge. The coloured light in the background is limited as well, so very bright artwork no longer washes out the text. This applies to all themes.
- Humble Bundle now shows how many unredeemed keys and DRM-free games it found, instead of just “0 games”. Redeemed keys are not counted, those games are listed under the platform where you redeemed them.
- Point at a day in the play calendar or in the chart of the last 30 days in your profile, and Leikora shows which games you played that day and for how long.
- Large libraries stay fluid. Leikora now only draws the covers near the visible part, keeps covers it has already drawn, and waits with background work while you type or scroll. Typing in the library filter reacts at once.
- After the start, the library is only redrawn if something in it has changed, not after every single platform. Platforms and images are refreshed a few seconds later, so you can use Leikora right away.
- If a friend has more than three linked accounts, the friends list shows one icon and the number of the others, so the name has room again. Point at the number to see all accounts.
- Storage moved from your profile to the settings.
- The installer no longer ticks “Create desktop shortcut” by default.

### Fixed
- The friends list now shows which game your Steam friends are playing. Leikora now asks several places at Steam for it, because the friend data itself often does not contain the game.
- Games without a picture in the release calendar, the store and the wishlist. Some shops list a game without a picture, or with an address that no longer exists. Leikora now looks for the right one, as it already did on the detail page.
- In the release calendar, the “Demo” badge no longer covers the shop icons.
- Background artwork in the store and the library was sometimes extremely blurred. That happened when a game had no wide artwork on Steam or the shop, and Leikora enlarged a small preview image instead. It now looks for other large images first, such as screenshots and artwork from the shops. If a game really has none, the store shows a soft glow in the colours of the game.
- Battle.net asks for your password again after a few hours before it shows your game list. Leikora then waited 30 seconds at every sync and showed an error. It now notices this quickly, keeps your games and shows the date of the list with a button to update it. You only need that after buying a game. Installed games and playtime are not affected.
- The sign-in window of Battle.net now ticks “Keep me logged in” for you, if Battle.net offers it. You can untick it.
- After signing in again, a platform could still count as signed out for a minute.

### Updating
If you used the installer, Leikora offers this version by itself, or under Settings, About and help. You can also download `Leikora_0.7.6_x64-setup.exe` below and run it. Your library, settings and sign-ins stay.

## 0.7.5
**The client closes after playing, even if you started more than one game, and your play history reaches further back.**

### Added
- Play sessions from the Steam log on your PC. Leikora now also knows when you played while it was not running, and in many cases years before you installed it. They fill the calendar, the days, the hours and the year in review. Each session is stored once and stays, and nothing counts twice: time that Leikora measured itself or that a platform reported is left out. Badges still only count from the day you installed Leikora. You can turn this off under Settings, Playing and library.
- For Nintendo, the playtime of each of the last few days, if Nintendo reports it.

### Fixed
- “Close the client after playing” only worked for the first game after Leikora had started the client. If you started a game again, or another one, Steam and the other clients stayed open. Leikora now remembers which clients it started and closes them 45 seconds after the last game. Clients you started yourself still stay open.
- The info symbol of Battle.net, Amazon Games, Riot Games and others now says that Leikora measures the playtime itself, no matter where you start the game.
- The tour now names the right place for repeating it: Settings, About and help.

### Updating
If you used the installer, Leikora offers this version by itself, or under Settings, About and help. You can also download `Leikora_0.7.5_x64-setup.exe` below and run it. Your library, settings and sign-ins stay.

## 0.7.4
**The artwork in the store follows the featured game.**

### Improved
- The artwork behind the store always belongs to the large featured game and fades over together with it. If a game has no wide artwork, its cover picture stands there softly blurred.
- When you come back to the store, the same featured game is still there.
- Search pages of all shops that you opened once are there at once for the next 24 hours. Leikora refreshes them in the background, and only changed prices are swapped.
- Sorting by price or discount asks Steam once for the whole list instead of again for every page.

### Fixed
- After many searches in a short time, Steam stops answering for a few minutes. Leikora now limits its requests so that this rarely happens. If it does, it stops asking, shows what it already has, says so, and goes on by itself.
- Games you added yourself no longer count as running forever when other programs, such as Leikora or Steam, sit in the same folder. Only the file you chose and what it starts count now, also when it starts the game from another folder. The storage page no longer counts the whole shared folder for such a game either.
- “Start with Windows” stays on after you install a new version over the old one. If an earlier update turned it off, choose it once more.
- Sofa mode reacts to your controller again when joysticks, a throttle or a wheel are connected as well. A controller always comes first now, and buttons or axes that are permanently on no longer block it.

### Updating
If you used the installer, Leikora offers this version by itself, or under Settings, About and help. You can also download `Leikora_0.7.4_x64-setup.exe` below and run it. Your library, settings and sign-ins stay.

## 0.7.3
**One friends list for all your platforms, playtime for every start, your Steam family, and a security check of the whole program.**

### New
- Your friends from Steam, Xbox, PlayStation, Epic, GOG, EA and Ubisoft in one sidebar. The button with the two people at the top shows and hides it, and it stays in place while you move between pages.
- See who is playing right now, who is online and who was last seen when. Where a platform does not tell the status, Leikora says so and puts those friends at the end. That group and the offline one fold away with a click. EA only gives the names.
- The status of your Epic friends works as soon as Epic is connected. Epic has no invisible status, so Leikora reports you as offline to every Epic friend right after it connects. You may still appear as away for a moment.
- Link the accounts of one person, and they appear only once.
- Ask Leikora to tell you when a certain friend comes online.
- Open a friend to go straight to the game they are playing, to the games you have in common on Steam, or to the Steam chat.
- The page of a game shows which friends are playing it right now.
- Rest the mouse on a shortened name, game or time to read it in full.
- Hide platforms you do not want to see in the list with a click on their logo.
- Playtime is now measured no matter how you start a game: from Leikora, its launcher or the desktop. Leikora only has to be running, the notification area is enough. Emulators still count only when started from Leikora.
- Idle time is counted separately. After ten minutes without input, or with the game in the background, time no longer counts as played. Playtimes from the platforms stay as they are. You can turn this off in the settings.
- Leave a single game out of the measurement under “Manage” on its page, useful for tools such as wallpaper programs.
- Games from your Steam family appear in the library with the name of the owner. Leikora shows when a family member is playing one, and whether a copy is still free. Shared games do not count as bought, so they stay visible in the store and out of your badges and statistics until you play them.
- The storage page lists games that are installed through more than one launcher and how much space you get back.
- Game and store pages show how many people are playing on Steam right now.
- Artwork in the background of more pages: the store shows one of the featured games, the wishlist a game from your list, and both change with every visit. For your profile you pick a game from your library and then one of its pictures.
- After an update, a window shows the highlights of the new version in your language. You can open it again under Settings, About and help.
- Without internet the store says so at the top of every page, and it reloads by itself once you are back online.

### Improved
- The store builds up many times faster, above all with a large library. It opens at once with what was loaded last and gets fresh offers in the background. New games and prices go in where you are not looking, so nothing jumps while you read. In games you can see, only the price changes. Leikora also refreshes the store while you are on other pages.
- The general settings are tidied up: language, region, start and window stay there. Playtime, Discord and the shelves moved to “Playing and library”, the sync interval to “Platforms”, and the tour, setup assistant and translation tool to “About and help”.

### Fixed
- Time while the PC was asleep no longer counts as playtime.
- A sync in the middle of a game no longer counts that time twice in the statistics.
- When a shop does not answer, Leikora no longer shows prices from last week as current, and it no longer reports the same price alert again.
- Offers from Nintendo and PlayStation that were saved with a wish no longer count as a sale forever.
- An expired sign-in is renewed in more places instead of showing old data.
- Epic wishlists work again by themselves after a short block by Epic, without a restart.
- “Store page” opens the shop of your country for PlayStation, Nintendo and Xbox instead of always the German one.
- Selecting several games in the library is no longer lost when covers or a sync finish in the background.
- In sofa mode the start button is right again after a game ends, and the arrow keys no longer skip a screenshot.
- Turning off a time reminder also cancels the “10 more minutes”.
- Amounts in different currencies are converted before they are added up in the bundle check and when importing purchases, and free games stay in the list when you change the currency.
- When the exchange rate for a purchase is missing, for example without internet, the spending page says what is not in the totals.
- Hidden games no longer count in the days, months and badges of your statistics.
- Series count only parts you own, not games from a subscription or your Steam family.
- Release dates are no longer a day early west of Europe.
- Many smaller fixes for keyboard focus, screen readers and slow connections.
- The scroll bar of a page starts below the menu bar, so you can grab it at the very top too.
- The year in review showed the total playtime of a game as if it had all been played in that year. It now uses the hours Steam counted for each year since 2022, and on other platforms only hours that belong to the year for certain. Where they are not known, Leikora says so.

### Security
No serious problem was found in the check, and several places are now stricter.

- Only the windows of Leikora itself can talk to the program. Sign-in windows are refused even if a website tries.
- Games and shop pages only open through the launchers Leikora knows and through secure web addresses. File paths and other programs are refused.
- Sign-in windows show the address of the website in their title, so you can see where you enter your password.
- Leikora cannot be embedded in another page, and pictures from the internet have a fixed size limit while loading.

### Updating
If you used the installer, Leikora offers this version by itself, or under Settings, About and help. You can also download `Leikora_0.7.3_x64-setup.exe` below and run it. Your library, settings and sign-ins stay.

## 0.7.2
**Sound in the trailer cinema, a tidier price comparison and a security update.**

### New
- The trailer cinema plays with sound, at 50 percent the first time. A volume control sits next to the buttons, and Leikora remembers your setting for every trailer in the cinema.
- Change the volume with the up and down arrow keys or the directional pad, and mute with M.

### Improved
- The price comparison lines up where each key is activated.

### Fixed
- Trailers with a separate sound track had no sound, in the cinema and on game pages.

### Security
- SQLite is updated to 3.55.0, which fixes CVE-2026-119375. Leikora only opens databases on your own PC, so the risk was low. Thanks to the tester who reported it.

### Updating
If you used the installer, Leikora offers this version by itself, or under Settings, About and help. You can also download `Leikora_0.7.2_x64-setup.exe` below and run it. Your library, settings and sign-ins stay.

## 0.7.1
**The first public release of Leikora: all your games from every launcher in one library, with a store that compares prices.** Free, open source, without an account and without API keys.

### Highlights
- **One library** for Steam, Epic, GOG, Xbox, EA, Ubisoft, Battle.net, Amazon, Humble Bundle, itch.io, IndieGala, Riot, Rockstar, HoYoPlay, Wargaming, Paradox, Minecraft, PlayStation, Nintendo and emulators.
- **Store with price comparison**, price alerts, free games, hidden gems, demos and a release calendar.
- **One wishlist** for all shops, with folders and optional sync to six platforms.
- **Your gaming life**: playtimes, achievements, spending, diary, badges and a yearly review to share.
- **Sofa mode**: the whole app with a controller.
- **17 languages** and shops, prices and currencies for more than 200 countries.
- **Private**: no telemetry. Your data stays on your PC, sign-ins are encrypted with Windows.

### Installing
Download `Leikora_0.7.1_x64-setup.exe` below and run it. It needs Windows 10 or 11, 64-bit, and no administrator rights. A setup assistant then helps you connect your platforms. Program and data live in one folder, `%LOCALAPPDATA%\Leikora`.

The installer does not carry a Windows certificate yet, so SmartScreen may warn about an unknown publisher. “More info”, then “Run anyway” continues. From this version on, Leikora updates itself, and it only accepts updates signed with its own key.

`latest.json` is for the updater. You do not need to download it.

### Good to know
- Only Steam has an official way to read a library. The other platforms can change something at any time. Leikora then shows an error and keeps what it knew.
- The translations were made with AI and have not been checked by native speakers yet. You can suggest better wording from inside the app.
- Idea, concept and decisions by Scarala, code written by AI (Claude Opus 5.6). The README says more.
- Something wrong? Settings, About and help, Create error report. It leaves out your credentials and names.

## 0.7.0 (unreleased)
- Starting with Windows: choose whether Leikora waits in the notification area, minimized in the taskbar or with its window open.
- Library images are loaded in the background as soon as Leikora runs, so covers are already there when you scroll. This pauses while you play.
- The favourite shop can also be one of the extra shops you turned on, such as Instant Gaming.
- Hidden gems in the store: games with at least 95 percent positive Steam reviews and between 500 and 12,000 of them, in five price ranges, sorted by your taste and mixed anew every day.
- A bar on the store page jumps to each section and stays at the top while you scroll.
- Follow studios. Leikora tells you about new announcements, release dates, releases and deals.
- Trailer cinema: matching trailers play one after another, also in sofa mode, and one button puts the game on your wishlist.
- A seasonal shelf in the library and in sofa mode, such as spooky games in October and cozy ones in winter. Seasons are swapped in the southern hemisphere.
- “I own it on disc” on store pages. The game counts as yours, and the store warns you before you buy it twice.
- Select many games in the library and set status, list, tag, favourite or hidden for all of them at once.
- Desktop shortcuts with the cover as icon, and `leikora://` addresses that start a game from a Stream Deck, a browser or other programs.
- Time reminder: once or every day at a time you choose, with a sound and a Windows notification.
- Battery level of your controller, and a note on each game page whether it supports controllers.
- Optional Discord status, also for emulators and your own games. Off by default.
- Milestones: a small congratulation for things like your 100th hour in a game or your 50th finished game.
- Leikora finds installed emulators and their game folders.
- Regions, revisions and discs of the same game become one entry. Leikora picks the version for your country, and you can choose another. DuckStation, RetroArch and Mednafen get a playlist for games with several discs.
- Improve translations from inside the app: click a text, write a better one and send it as a prepared GitHub issue.
- Tells you when a provider has an outage, instead of showing only a failed sync.
- Faster and lighter: large libraries load quicker, the trailer player loads only when needed, starting with Windows no longer opens a hidden window, and Leikora gives memory back while you play or while it sits in the notification area. Settings, About shows start time and memory use.
- Best rated on Steam now really sorts by rating.
- Arabic and Hebrew with a mirrored layout.
- Seventeen languages: German, English, French, Spanish, Italian, Brazilian Portuguese, Polish, Dutch, Czech, Turkish, Russian, Ukrainian, Japanese, Korean, Simplified Chinese, Arabic and Hebrew. On first start Leikora follows the language of Windows and falls back to English. You can change it at any time in the assistant or the settings.
- Works in more than 200 countries. The country is taken from Windows and can be changed. It decides which shops appear and which prices apply; shops that do not sell in your country stay hidden.
- Prices come in the currency the shop really charges in your country. If that is not your own, the converted amount is shown next to it, and sorting, price filters, wishlist totals and price alerts compare converted amounts.
- Nintendo prices now also cover the United Kingdom, the United States, Canada, Mexico, Brazil, Argentina, Chile, Colombia, Peru and Japan. PlayStation prices cover every country whose store can be read.
- Purchases in other currencies count towards your spending, converted at today’s rate and marked with ≈.
- Purchase imports understand the currency signs and month names of all supported languages.
- Renamed to Leikora. Library, settings, sign-ins and autostart from the old name are taken over on first start.
- No API keys needed any more. Game lengths are estimated from the playtimes of recent Steam reviewers, release dates for PlayStation and Epic come from Wikidata, and artwork to choose from comes from Steam, GOG and Epic. IGDB and SteamGridDB are gone.
- Notification bell with price alerts, giveaways, releases, game updates, expiring Humble keys, the weekly goal and sync problems. Pick off, bell, or bell and Windows for each kind, in the setup assistant or under Settings, Notifications.
- Humble keys have their own page: find duplicates and keys that expire soon, and collect the ones you want to give away.
- Wishlist games show their release date, and Leikora tells you when they are out.
- Pending updates for installed games from Steam, Epic and GOG in one list.
- Emulators: add a folder of games per system, with covers and playtime.
- Closing the window asks whether to quit or keep running in the notification area. The choice can be remembered and changed in the settings.
- Weekly achievement goal with suggested games and a streak.
- Riot Games: all games show up when the Riot Client is installed, not only installed ones.
- Fixed: connecting Humble Bundle works with the redesigned website, including sign-in with Google.
- The library only shows games you own. Xbox and EA games you merely played through Game Pass or EA Play appear when you select that subscription under My subscriptions, or when you turn off hiding them.
- Choose your own profile picture, on the profile page or in the new profile step of the setup assistant, which also asks for your name.
- Choose how often accounts are synced: at every start, every few hours or days, or only by hand. The default is once a day. Installed games are still found at every start.
- Fixed: a picture folder called "Desktop" was taken for screenshots of the app "Desktop+".
- Shops that do not have a game are no longer listed in its price comparison.
- Trailers on game pages start by themselves, without sound.
- Fanatical and GamersGate prices come straight from the shops, in your currency, and links open the shop itself. Redirects through CheapShark, which did not open for everyone, are gone, and so are its US prices.
- Fixed: the text in some dropdowns was cut off at the bottom, such as the year in the yearly review.
- Price checks retry when a shop is overloaded, and a shop that does not answer is named without a technical error message.
- Epic prices, deals, search results and links now come from the Epic store itself, in your currency and without an Epic account. CheapShark is no longer used anywhere.
- The setup assistant asks whether you want extra shops such as Fanatical, Gamesplanet, Green Man Gaming and GamersGate, and which ones.
- IndieGala is one of the extra shops now. Its deals appear in the store and in price comparisons without the IndieGala client, and it can be switched off like the others.
- Instant Gaming is a new extra shop in price comparisons and price alerts. Only games in stock that can be activated in your country are shown. Keys for Xbox, PlayStation and Nintendo are listed below the PC offers if you use that platform, and they do not trigger price alerts for PC games.
- Eleven new themes, including three more light ones. Custom theme folders are gone, the colour pickers stay.
- Epic game pages now show the full description, screenshots, trailers, genres, features, developer, publisher, release date, system requirements, languages and rating. GOG pages gained features, developer, publisher, languages and requirements. Games only sold by Microsoft, Nintendo, Amazon or PlayStation have details too.
- Achievements from Epic, GOG and EA count in your profile, and the full achievement list opens for Steam, Epic, GOG, EA, Xbox and PlayStation.
- Game pages in the library list release date, developer, publisher, ratings and features, and name the source.
- Games you added yourself can be edited: name, program, launch options and cover. Playtime, rating, notes and lists move along with a new name.
- Missing covers, backgrounds, descriptions, screenshots and trailers are filled in from the open game database behind GOG Galaxy, without an account or key. It is only asked where the shop itself has nothing.
- Game pages show the logo of the game in place of the plain title.
- Wishlists from Epic, PlayStation and Nintendo are imported too, next to Steam, GOG and Xbox.
- Settings start with General.
- Fixed: Riot Games, Paradox, Green Man Gaming and GamersGate showed a coloured dot instead of their logo.
- Settings, Platforms is split into platforms you connect with an account and platforms read straight from the launcher.
- New program icon.
- Fixed: Steam profile pictures of you and your friends were not shown.
- Sofa mode now covers the whole app: store, library, profile, wishlist and settings can all be used with a controller or the arrow keys, at a size made for the television. It has its own on-screen keyboard, pickers for lists, dates and colours, a menu, and shows the buttons of Xbox and PlayStation controllers. Leikora can start in sofa mode.
- The release calendar can be searched for a title. Busy days no longer hide their date behind shop logos.
- Wishes can go to your accounts: tick Steam, Epic, GOG, Xbox, PlayStation or Nintendo when you add a game, and Leikora puts it on that wishlist too, also for many games at once. Saving is possible once every shop has answered whether it has the game. Removing a game asks whether it should disappear there as well. Can be switched off under Settings, Store and prices.
- Wishlist folders: create your own folders and put games into one or more of them, by drag and drop, with the folder button, or for many games at once with “Select”. Adding a game to the wishlist asks for its folders. Picking a folder shows only its games. Folders survive a sync and can also be chosen on the store page of a game.
- Tidier wishlist: total price of what you see, a filter for games that are not out yet, and a compact price alert.
- New store header: one card per shop with its number of deals and best discount, which opens the deals of that shop. The original stores moved to a button of their own.
- The six featured games at the top change every time the store is opened, and no longer appear again further down.
- Store: choose a launcher for the deals. The list is loaded again so it is full.
- "Last played" for Epic, which Epic itself does not report: Leikora takes it from the Epic launcher, your latest achievement, Windows and growing playtime. The same clues help every other launcher.
- Games show since when you own them (Epic, Xbox), when you first played them (Steam, PlayStation, Nintendo), playtime of the last two weeks (Steam) and how often you started them (PlayStation). Achievements show the day you unlocked them.
- Profile: your accounts with name, picture, level, Gamerscore and platinum trophies, "On this day", how your collection grew per year, two new records and a new badge.
- "Sync all now" button under Settings, Platforms.
- Titles and names use a normal typeface instead of the extra wide one.
- Fixed: the selected theme was squashed in the theme list.
- The release calendar names shops it hides because they are not connected.
- Fixed: playtimes from Epic, GOG, EA and Xbox were missing. They are now read from your account, for GOG also from Galaxy. EA and Galaxy also provide when you last played.
- Ubisoft Connect has a sign-in, which adds playtimes and shows your games even without the client. Without an account, games still come from the installed client.
- When a service does not answer, known playtimes stay instead of dropping to zero, and the platform shows a note.
- Fixed: time measured by Leikora itself was missing from the per-platform statistics, and counted twice when a platform listed the same game twice.
- Fixed: Nintendo sign-in was not picked up. Leikora now reads all digital purchases instead of the last two years, plus played cartridge games, with playtime.
- Fixed: Steam review scores were missing since Steam moved them to a new address.
- Removed the phone view and plugins.
- The code has been cleaned up and split into smaller files by topic.
- The wishlist can be filtered by the store whose wishlist a game is on, or by games that are only in Leikora.
- New notification when wishlist games go on sale. Each sale is reported once, and again only when the price changes or a new sale starts. Several new sales share one notification.
- Release notifications now cover every wishlist game that Steam knows, not only those in the release calendar, and arrive once the game is really out.
- Fixed: error messages from Steam and GOG could contain sign-in tokens. Old messages of that kind are deleted.
- Fixed: a release was announced again every six hours.
- Fixed: a double click could start a game twice. A start you cancelled no longer blocks the game for ten minutes.
- Fixed: playtime was lost when Leikora was closed during a game, and display and volume came back wrong after two games ran at once.
- Fixed: games, trophies or playtimes could disappear for a while when Epic, PlayStation, Nintendo or EA did not answer properly.
- Fixed: old profile data, friends and achievements stayed after disconnecting an account.
- Fixed: the wishlist of an account was not read when its playtimes or achievements failed.
- Fixed: changes made at the same moment could overwrite each other.
- Fixed: prices in another currency could be shown as the best price.
- Fixed: messages were hidden behind open dialogs, and buttons in dialogs reacted twice to a double click.
- Fixed: going back in the store showed the wrong search, and pages jumped to the top after small changes.
- Fixed: confirming a search with the on-screen keyboard in sofa mode started a game.
- Fixed: the bundle check gave a verdict although prices were missing.
- Error messages, platform notes, window titles and the notification area menu are in English when Leikora is.
- Badges are reworked and have their own page in the profile: 20 badges with four levels each. They count what you play instead of what you own, with a cap per game for hours and achievements. Every badge shows its rule, the next step and the games behind it. Levels you reached are kept, and a new level shows up in the notification bell.
- An info symbol next to every platform, in the settings and in the setup assistant, shows what Leikora can do with it.
- Fixed: the Nintendo wishlist could not be read. It now comes from the Nintendo website, which asks for a one-time sign-in there. Messages about wishlists say what to do instead of showing a raw error.
- After the setup assistant, Leikora offers a guided tour through its areas. It can be repeated under Settings, General.
- The free game of the Epic Games Store now comes straight from Epic, on the shelf and in the notifications. It switches within about a minute, holiday mystery games included, and stays visible if you own the game in another store.
- New installer for sharing Leikora (`installer.bat`).
- Fixed: Leikora could register itself for autostart from a temporary folder, for example when opened straight from a download. Windows Defender treats that as an attack. Autostart is now blocked there and a message explains what to do.
- Import your purchases from Steam, Epic, GOG, Humble Bundle, Battle.net, Xbox, PlayStation, Nintendo and EA under Profile, Spending. Gifts for others, market transactions, wallet top-ups, refunds and free games are not counted. You see everything before it is saved, and one click removes an import again.
- Purchase import: reading shows its progress, continues after short interruptions and keeps what it already has if a shop stops answering. Epic is read in larger steps. Nintendo works with the new eShop page. EA switches to all orders by itself.
- Sign-ins on shop websites now last after the window closes, so importing purchases asks for them far less often.
- Purchases can cover several games, for example a bundle. Games already listed separately can be merged into one purchase.
- Track in-game purchases per game, also for free games. They count towards spending and cost per hour.
- The list of all purchases is split into pages and can be filtered by kind.
- The recently played shelf shows the platform badges.
- Right-click the Leikora icon in the taskbar to start a recently played game, open the daily suggestion or enter sofa mode.
- Game series: see all parts in order, which ones you own and finished, and what the missing ones cost right now. Open it from the library or from any game page. Series come from Wikidata and can be turned off in the settings.
- The yearly review image comes in three shapes: post, story and a wide one for Discord.
- Create an error report under Settings, About and help. It leaves out credentials, names and account numbers, is shown in full, and is only shared if you do it yourself.
- Leikora checks GitHub once a day for a new version and can install it with one click when it was set up with the installer. Updates are signed. The check can be turned off.
- Purchase import: Epic reads the new account page and is done in seconds instead of hanging. EA reads all orders instead of the last 30 days. Nintendo purchases are found again. If a shop shows no purchases, Leikora now says so, including when Humble has not moved older orders to its new site yet.
- Artwork is stored on your PC. Covers load instantly after the first time and also without internet, and addresses without an image are no longer tried again and again. The store holds up to 600 MB, removes what you have not seen for longest, and can be emptied under Settings, Appearance.
- The data folder is much smaller. Caches of the main window and of the sign-in windows are cleaned up at every start and after signing in. Sign-ins stay.
- Artwork is scaled down with a bicubic filter, so lettering on covers and logos stays sharp.
- Amazon Games shows since when you own a game, and its Prime games can be imported as free games.
- Purchase import also records games you got for free. They have their own list and do not change averages or the number of purchases.
- Game showcases: a calendar of Nintendo Directs, State of Play, Xbox showcases, Summer Game Fest, The Game Awards and many more, from 2016 to today, with dates in your time zone and an optional reminder. Every showcase has a page with the games shown, trailers, links to the shops and the wishlist button. New dates and games arrive without an update of Leikora. If a source cannot be read, the page says so. The games of a showcase can be searched, filtered by genre, price, release and shop, and sorted.
- Showcase recap: after a showcase, "In it for you" lists games from your wishlist, from series you own and the best matches for your taste. Leikora sends a note when something of yours was shown.
- Demo radar: games with a demo are marked on the wishlist, on showcase pages and on store pages, can be filtered, and Leikora tells you when a wishlist game gets one.
- The release calendar marks games with a demo on Steam or Nintendo and can show only those.
- The store has a row with new demos picked for your taste, and all games can be filtered for demos, from Steam, GOG and Nintendo.
- Store pages show the artwork of the game behind the title, like the library. These pictures are loaded when you open the page and are not kept on your disk.
- "What should I play today?" leaves out demos in your library unless you switch them on. It can also suggest nothing but demos, including ones from Steam, GOG and Nintendo that are not in your library.
- Early Access check: store pages and the wishlist show when an Early Access game last got an update and warn when it has been quiet for half a year. Leikora tells you when a game from your library or wishlist leaves Early Access.
- Expansions: the page of a Steam game lists its expansions, which ones you are missing, what they cost and whether a complete edition is cheaper. What you own is read through your Steam sign-in; if Steam asks for a new one, a button opens its window. A page in the library does this for your favourite and most played games.
- The spending page lists the games you bought but never played, most expensive first. Click the figure or pick the view in the list of purchases.
- Importing purchases from Steam also recognises games you were given and games activated by key. Gifts are recorded at no cost. For keys Steam knows no price, so you can enter it during the import or later in the list of purchases, which has its own views for gifts and for keys without a price.
- Co-op round: pick friends in your profile and see which game costs least for the whole group when someone still needs a copy.
- The guided tour covers showcases, expansions and playing with friends.
- The Long haul badge also counts finished games you spent at least 40 hours in yourself, not only games that usually take that long.

## 0.6.0 (unreleased)
- The store front combines all shops. Deals, popular games and new releases share one list each, with a shop badge on every game. The same game in several shops appears once, with the lowest price.
- New "More games" page: browse every shop at once by genre, price, discount, mode, rating and release date, sorted your way, as a grid or a detailed list. Store search uses it too.
- New shops in the catalogue: Xbox, Nintendo eShop, PlayStation Store (current deals), IndieGala, Gamesplanet, Green Man Gaming, Fanatical and GamersGate. Key shops can be switched off one by one.
- Local prices from Gamesplanet, Green Man Gaming and IndieGala in the price comparison and price alerts.
- The release calendar now includes GOG, Xbox and Nintendo, shows a badge per shop and can be filtered by shop.
- New launchers: Humble Bundle (including unredeemed keys), IndieGala, Riot Games, HoYoPlay, Wargaming, Paradox and Minecraft.
- Only connected shops are shown throughout the store, calendar, giveaways and price comparison. The profile keeps platforms that were connected before. Can be changed under Settings, Store and prices.
- IGDB setup is an optional step of the setup assistant and tests the connection. Features that need IGDB stay hidden until it is connected. With it, the calendar also gets dates for PlayStation and Epic.
- Removed GG.deals and egdata.app. The lowest price now comes from Leikora's own price history.

## 0.5.0 (unreleased)
- "Can my PC run it?" compares your graphics card, processor, memory and free space with the requirements on Steam.
- Games you own more than once show which copy is the better choice, based on playtime, achievements and what is installed.
- Pick your own cover and background per game: from a file, a web address or SteamGridDB (free key).
- Diary: after playing, Leikora asks briefly how it was. Entries appear on the game page, in your profile and in the year in review.
- Screenshots from Steam, the Xbox Game Bar, NVIDIA and your game folders in one place.
- Launch profiles per game: start programs, switch displays and set the volume before a game, and put everything back afterwards.
- Mods: shows whether a game has mods on Nexus Mods or in the Steam Workshop and opens your mod folders.
- Update list with news and patch notes for your installed games.
- Bundle check: shows what you already own in a bundle and whether the rest is worth the price.
- Announced Steam sales are part of the buying advice, the store front and the release calendar.
- Similar games on every game page, from your own library and from the store.
- Phone view on your home network: browse library and wishlist and start installations on the PC. Off by default, protected by a key.
- Buying advice no longer compares today's price with itself.

## 0.4.0 (unreleased)
- New profile page with overview, statistics, achievements, friends, spending, year in review and storage. It includes a map of your playtime, a day-by-day calendar, records, badges, genres, studios and your backlog.
- Setup assistant on first start: language, theme, accounts, store and quick start. It can be opened again under Settings, General.
- "What should I play today?" suggests a game from your library based on time and mood and says why.
- Status for every game (playing, up next, started, finished, dropped), star ratings, your own lists and lists that fill themselves by rules.
- Achievements from Steam, Xbox and PlayStation, with rarity for Steam games.
- Steam friends: see which games you all own and what you can play together.
- Spending: yearly budget, cost per hour and a record of purchases. Prices of games bought through Leikora are recorded automatically.
- Year in review with an image to save or copy.
- Storage: drives, game sizes and games you have not played lately, with a button to uninstall several at once.
- Quick start: press Ctrl+Alt+P anywhere, type a title, press Enter. The keys can be changed.
- Sofa mode (F11): full-screen view for TVs and controllers.
- Leikora can keep running in the notification area and start with Windows. Both are off by default.
- Store front: deals from Steam, Epic Games and GOG are sorted by what you play. This is worked out on your PC and can be switched off.
- Store front: Epic Games deals now have their own row, and there is a button for every shop that opens it in its client, or in the browser if the client is missing.
- Free games from Epic, GOG, Steam and Amazon in one row, with an optional notification for new ones. Finds by GamerPower.com.
- Price history with a hint whether to buy now or wait.
- Games in PC Game Pass and EA Play are marked in the store.
- Removed the self-hosted proxy and IsThereAnyDeal.

## 0.3.0 (unreleased)
- New interface: rounder, calmer and without fixed bars. The artwork of the current game lights up the whole window.
- The library opens with a stage for recently played games. Hover or focus a picture to bring that game to the front.
- Installed games are shown in full colour, games that are not installed are dimmed.
- The game list on the side is now optional and can be switched on with the list button.
- Library filters stay reachable while scrolling.
- Price comparison shows the selected shop with a large price next to the list.
- New default colours for the "Nacht" theme, new typefaces, switches instead of check boxes.
- The Windows title bar follows the theme colours (Windows 11).
- Launcher logos replace the coloured dots on covers, game pages, the price comparison and in the settings. They are loaded from the providers' own sites, with the dot as a fallback.
- The store front hides games you already own (can be switched off in the settings).
- "More deals" for Steam, GOG and Epic Games on the store front, with page-by-page loading. Epic deals show US prices.
- Release calendar on the store front: upcoming games by month with artwork, a day view, games without a fixed day, and a filter for your wishlist.
- Epic Games Store: prices in your own currency for most games once your Epic account is connected, in the price comparison, search, wishlist and deals. Optional egdata.app key for smaller games. Epic exclusives now show up in search with description and pictures.
- Average playtimes (main story, with extras, completionist) from IGDB next to your own playtime, plus a button that opens the game on HowLongToBeat.
- Wishlists from Steam, GOG and Xbox are imported on sync. Games removed there disappear here too; nothing is changed in the accounts.
- The wishlist can be filtered and sorted, for example by discount.
- Recently played shows upright covers and switches to the wide artwork on hover, both with the game logo.
- Fixed the "Starting …" notice staying on screen after installing a game or when a client did not start.
- Leikora.exe now runs on its own, WebView2Loader.dll is no longer needed next to it.

## 0.2.2 (unreleased)
- Removed the direct Epic Games Store price lookup, because Epic blocks automated requests. Epic now shows the US price from CheapShark if known, otherwise a link to the store page.
- Store search also finds games that are on neither Steam nor GOG.

## 0.2.1 (unreleased)
- Xbox: new sign-in with a code entered at Microsoft, because Microsoft switched off the old way (error 403).
- Xbox: purchased Microsoft Store games now appear too, not only played ones.
- Fixed Steam sign-in stopping at the discovery queue instead of connecting the account.
- Amazon Games and GOG: the built-in window picks up the sign-in code before the next page loads, and is now the suggested way.
- Connecting an account now shows as connected right away; games are read afterwards with a visible status.
- Faster first sync for Epic Games.
- Sign-in windows now also react when a site changes pages without reloading.
- Added a sign-in log (`anmeldung.log` in the data folder) that lists visited pages without any codes or tokens.

## 0.2.0 (unreleased)
- Fixed Steam sign-in ending on the Steam home page.
- Fixed sign-in buttons for Google, Apple and others doing nothing.
- Added browser sign-in for Epic Games, GOG and Amazon Games.
- Fixed Xbox sync failing with error 403.
- Amazon Games now connects to your account, because the Amazon app stores its game list encrypted.
- Price comparison works without any key: Steam, GOG, Epic Games Store and Microsoft Store in local currency, more shops through CheapShark with US prices.
- Added optional GG.deals support for the best local price and the all-time low.
- Added store rows for GOG deals and free games on Epic.
- Removed Legacy Games, which is shutting down.

## 0.1.0 (unreleased)
- First working version: library, store with price comparison, wishlist with alerts, themes, custom colours, plugins.
- Built-in platforms: Steam, Epic Games, GOG, Xbox / Microsoft Store, EA App, Ubisoft Connect, Battle.net, Amazon Games, PlayStation, Nintendo, Rockstar Games, itch.io and custom games.
