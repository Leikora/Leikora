# Privacy

Leikora has no user account, no telemetry and no advertising. Nobody receives data about you from Leikora, including its author. The only server of its own provides a public list of game showcases to download.

## What stays on your PC

Your library, playtimes, purchases, diary, notes, wishlist and settings are stored in `%LOCALAPPDATA%\Leikora\data`. Sign-in tokens are encrypted with Windows (DPAPI) and tied to your Windows account. The sign-in windows keep their cookies in the same folder. Artwork is stored there too, so it loads quickly and works offline; you can delete it under Settings, Appearance. To remove everything, tick “Delete the application data” when you uninstall Leikora, or delete that folder.

## Who Leikora talks to

Leikora only connects to other services to do what you use it for. Each service sees your IP address, as with any website.

- **Platforms you connect** (Steam, Epic, GOG, Xbox, EA, Ubisoft, Battle.net, Amazon, Humble Bundle, PlayStation, Nintendo): sign-in, your games, playtimes, achievements, wishlist and, if you import them, purchases. You sign in on the website of the platform. Leikora does not see your password.
- **Shops** (the platforms above, Gamesplanet, Green Man Gaming, IndieGala, Fanatical, GamersGate, Instant Gaming): prices and store pages of the games you look at or have on your wishlist.
- **Status pages** of Epic, PlayStation and Xbox, and a short request to Steam, GOG and Humble Bundle: whether the service has an outage. Nothing about you is sent.
- **Steam store**: hidden gems, the games of studios you follow, for which Leikora sends the name of the studio, demos, Early Access status, update dates and expansions. Leikora sends Steam numbers of games. If Steam is connected, it also asks with your sign-in which expansions you own and, when you open the friends page, which games your friends show publicly. The answers stay on your PC.
- **Wikidata**: release dates and game series. Leikora sends Steam numbers of games, not who you are.
- **Exchange rates**: once a day at most, a public file with exchange rates (fawazahmed0/exchange-api) from cdn.jsdelivr.net, or latest.currency-api.pages.dev if that fails. Nothing about you is sent.
- **leikora.scarala.de** and **Nintendo**: dates of game showcases and the games shown there. Leikora only downloads public files and sends nothing about you or your library. The list on leikora.scarala.de comes from IGDB.com.
- **GamerPower**: list of free games. **GOG GamesDB** and **libretro-thumbnails**: artwork and descriptions. **Nexus Mods**: mods for a game. **YouTube**: preview images of some trailers. The trailer itself opens in your browser when you click it.
- **Discord**: only if you turn on the Discord status. Title, platform, cover address and start time of the running game go to the Discord app on your PC, which shows them on your profile. Hidden games are left out.
- **GitHub**: once a day, whether there is a new version. You can turn this off under Settings, About and help.

Translation suggestions open as a prepared page on GitHub in your browser. You decide there whether to send them.

Wishlist changes are only sent to a platform if you turned that on.

## Error reports

An error report is only created when you click the button. It is shown to you in full, with credentials, names, email addresses and account numbers removed, and it is not sent anywhere unless you paste it somewhere yourself.
