# Privacy

Leikora has no user account, no telemetry and no advertising. Nobody receives data about you from Leikora, including its author. The only server of its own provides a public list of game showcases to download.

## What stays on your PC

Your library, playtimes, purchases, diary, notes, wishlist and settings are stored in `%LOCALAPPDATA%\Leikora\data`. Sign-in tokens are encrypted with Windows (DPAPI) and tied to your Windows account. The sign-in windows keep their cookies in the same folder. Artwork is stored there too, so it loads quickly and works offline; you can delete it under Settings, Appearance. To remove everything, tick “Delete the application data” when you uninstall Leikora, or delete that folder.

The version from the Microsoft Store keeps its data in `%LOCALAPPDATA%\Packages`, in the folder of the app. Windows deletes it when you uninstall Leikora. If the other version is installed on the same PC, the Store version copies its library once at the first start and leaves the original as it is.

To measure playtime, Leikora checks every few seconds which program is in front and whether there was any input from mouse, keyboard or controller. It does not record what you type or which other programs you use. Only the start and length of game sessions are saved. You can turn this off under Settings, Playing and library.

Leikora also reads the log files of Steam on your PC to find play sessions it did not measure itself. If several Steam accounts use the PC, it checks there which one was signed in and leaves out the others. It saves only the game, the start and the length of a session, and sends nothing. You can turn this off in the same place.

## Who Leikora talks to

Leikora only connects to other services to do what you use it for. Each service sees your IP address, as with any website.

- **Platforms you connect** (Steam, Epic, GOG, Xbox, EA, Ubisoft, Battle.net, Amazon, Humble Bundle, PlayStation, Nintendo): sign-in, your games, playtimes, achievements, wishlist and, if you import them, purchases. For the friends list Leikora also asks Steam, Xbox, PlayStation, Epic, GOG, EA and Ubisoft for the names, pictures and online status of your friends: about once a minute while the list is open, otherwise every five minutes. Click a logo in the list to leave a platform out. For the status of Epic friends, Leikora stays connected to the chat server of Epic while it runs, and reports you as offline to your Epic friends right after connecting. This connection ends when you hide Epic in the list. They may see you as away for a moment. The list stays on your PC. You sign in on the website of the platform. Leikora does not see your password.
- **Shops** (the platforms above, Gamesplanet, Green Man Gaming, IndieGala, Fanatical, GamersGate, Instant Gaming): prices and store pages of the games you look at or have on your wishlist.
- **Status pages** of Epic, PlayStation and Xbox, and a short request to Steam, GOG and Humble Bundle: whether the service has an outage. Nothing about you is sent.
- **Steam store**: hidden gems, the games of studios you follow, for which Leikora sends the name of the studio, demos, Early Access status, update dates and expansions. Leikora sends Steam numbers of games. If Steam is connected, it also asks with your sign-in which expansions you own and, when you open the friends page, which games your friends show publicly, and for your year in review how long you played each game per month. If you are in a Steam family, Leikora asks which games are shared with you, by whom, and whether a member is playing one of them. Turn this off under Settings, Playing and library. For the number of current players it sends the Steam number of the game. The answers stay on your PC.
- **Wikidata**: release dates and game series. Leikora sends Steam numbers of games, not who you are.
- **Exchange rates**: once a day at most, a public file with exchange rates (fawazahmed0/exchange-api) from cdn.jsdelivr.net, or latest.currency-api.pages.dev if that fails. Nothing about you is sent.
- **leikora.scarala.de** and **Nintendo**: dates of game showcases and the games shown there. Leikora only downloads public files and sends nothing about you or your library. The list on leikora.scarala.de comes from IGDB.com.
- **GamerPower**: list of free games. **GOG GamesDB** and **libretro-thumbnails**: artwork and descriptions. **Nexus Mods**: mods for a game. **YouTube**: preview images of some trailers. The trailer itself opens in your browser when you click it.
- **Discord**: only if you turn on the Discord status. Title, platform, cover address and start time of the running game go to the Discord app on your PC, which shows them on your profile. Hidden games are left out.
- **GitHub**: once a day, whether there is a new version. You can turn this off under Settings, About and help. The version from the Microsoft Store does not ask GitHub, it is updated by the Store.

Translation suggestions open as a prepared page on GitHub in your browser. You decide there whether to send them.

Wishlist changes are only sent to a platform if you turned that on.

## Error reports

An error report is only created when you click the button. It is shown to you in full, with credentials, names, email addresses and account numbers removed, and it is not sent anywhere unless you paste it somewhere yourself.
