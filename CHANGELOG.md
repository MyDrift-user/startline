# Changelog

What changed for people using Startline, compared with the version before. A release's notes on GitHub are its section here.

## Unreleased

### Microsoft 365
- The app registration and the tenant can be entered under Settings > Microsoft 365 > Advanced. A fixed M365ClientId or M365TenantId policy still wins and locks them; a policy default, the installer's or the one built in is used while they're empty. Changing either signs the account out cleanly first
- When the organization's sign-in rules (Conditional Access, a device that isn't compliant, an account not assigned to the app) stop a sign-in, the page says so, with Microsoft's reason in the tooltip and Sign in again beside it, instead of a sign-in loop. Multifactor authentication just asks you to sign in again
- A permission nobody agreed to yet no longer claims your organization has to approve Startline: signing in again asks you
- Accounts sign in at "organizations" when no tenant is set, so a personal Microsoft account is never offered
- The Microsoft 365 page shows its state as one line with a warning icon and the reason in the tooltip, and its controls stay where they are

### AI
- API keys are kept in Windows Credential Manager, and can be given or changed for any profile, the organization's too, with the key button on its row. Keys saved by 0.0.3 move there by themselves
- An organization's own endpoint or gateway (Azure OpenAI, API Management, any that takes a Microsoft Entra token) can sign in with your Microsoft 365 account instead of a key: `entra` in the AiProfiles policy, or Sign in with Microsoft 365 when adding an OpenAI-compatible profile
- The AiApiKey policy is no longer read: a key in it was readable by every account on the PC. Remove it and revoke the key; Startline notes it in its log while it's there
- A key or token is only ever sent over https, or to this PC
- Pictures in answers are links to them: a picture loads by itself, and its address could carry the conversation to whoever a web page the model read told it to send it to
- A provider that stops answering ends the question after a while instead of keeping it waiting for good, and Esc stops it at once

### Security and reliability
- On an install for the whole PC, only an administrator can switch automatic updates off: the switch is a value under HKLM\Software\Startline now, and Settings asks Windows for administrator rights to change it. The file in ProgramData that any account could write first is no longer read, so a switch set there before is on again
- Calendar passwords are kept in Windows Credential Manager (moved there by themselves), and only sent over https or to this PC
- Links from Microsoft 365 and calendar files open only as web pages, mail, calls or Teams, never as a file or program
- Every request to Microsoft, a calendar or the bank has a time limit, and an update download too
- A calendar file with an absurd event length, or a site picture claiming a huge size, can no longer end Startline
- The settings file keeps a backup: a damaged one is put aside and the last good one used, instead of starting over with defaults
- startline.log in the settings folder notes warnings and why Startline stopped, never a key, token or anything you wrote; VerboseLogging = 1 under HKCU\Software\Startline adds details
- Fixed settings show a lock beside them, with "Managed by your organization" in its tooltip, instead of a line of text under each

### Start key and taskbar
- The Start key keeps working after Windows drops a slow keyboard hook: the hooks run on a thread of their own and are put back when Windows took them away, after unlocking and after sleep
- Another program's own Start shortcuts that send keys of their own (a remapper, a file manager keeping Start + E) no longer open Startline as well
- Holding Start + S, or tapping S again, no longer opens Windows Search behind Startline's
- The taskbar's buttons are looked for when they may have moved, instead of every few seconds, and nothing is polled while the Start key isn't taken over

### Indexing
- Changes to files are applied in batches, without searching the whole index for each one, so a large unzip or checkout no longer holds up search
- The index is saved every half hour at most and when Startline ends, instead of every five minutes, and what changed is kept across a restart
- Deleted files are cleaned out of the index as it goes, a damaged index file is refused rather than ending search, and the app icons cache stays bounded
- modified:>date and size:> are strict now, as they read

### Search
- The calculator, clipboard, sound output and phone rows are under "Answers" in the results, so they no longer share a name with the Quick actions section of the menu; their Settings card is called Answers too
- The line under a result says what it is ("Currency, rates of 2026-12-04", "Turns it on"), and no longer what Enter does: that is in the tooltip, as for the other results
- Enter opens the Best match also when it came in after other results, such as a bookmark found after a file; the first result to arrive no longer keeps the selection unless you moved it with the keys

## 0.0.3

The calculator is a real one now, with currencies and time zones; the menu can show today's calendar and your unread mail inside it; and you can subscribe to any calendar by its address.

### Start menu
- Two new sections, off until you switch them on under Settings > Start menu: Today, the day's events with Join for online meetings, and Unread mail, the newest unread messages of your Microsoft 365 inbox. Drag them where you want them, as the other sections; they show in the Windows 11 and Startline looks (#6, #7)
- Calendars by their address under Settings > Start menu > Calendars: a published ICS calendar (https:// or webcal://, such as a Google or Outlook calendar's secret address or a list of holidays) or a CalDAV calendar, with a user name and password if it needs them. Repeating events, moved and cancelled ones and time zones are worked out. They show in Today and beside the menu, with or without Microsoft 365, are read every 15 minutes at most while a calendar shows, and work offline (#6)
- The calendar beside the menu has a switch of its own, so the calendar can be in the menu only, and no longer leaves an empty gap under the last hours late in the day
- Start + any other key reaches Windows and every other program that watches the keyboard exactly as pressed, so their own Start shortcuts, such as another file manager's Start + E, always work beside Startline. Only a lone Start press is taken: its release is handed on behind an unassigned key, so Windows' own menu stays shut
- Clicking where the Start or search button would be no longer opens Startline while a full-screen app, a video or a full-screen remote desktop covers the taskbar (#4)
- A Quick actions section, off until you switch it on: Phone Link, Mobile devices, a screenshot, the clipboard history, emoji, cast, project, Task Manager and lock, one click each; Settings > Start menu picks which. Phone Link shows only where it is installed (#3)
- Symbols beside results (the calculator, bookmarks without a site picture, settings) are plain, without a tinted box

### Search
- The calculator understands far more: functions and constants such as sqrt(2) or sin(30°), number bases (255 to hex), exact big numbers, and conversions between hundreds of units with every prefix, such as 100 mph to km/h, 1 acre to m^2 or 60 W * 3 h to kWh
- Currencies, such as 100 usd in chf, at the European Central Bank's daily rates for 30 currencies, read once a currency is asked for and kept for offline use. It has a switch of its own under the calculator
- The time elsewhere: time in tokyo, or 15:00 new york in zurich
- Dates such as today + 1 month - 2 days, in English, German and Italian
- A phone number typed into search can be called on your phone through Phone Link, with a switch of its own (#3)
- Only what a result was found by is picked out in its name: a word's start, a piece of two letters or more, or the initials. A web search, a question, a sum and a phone number no longer have stray letters marked (#5)
- The bookmarks an organization puts into Edge, Chrome, Brave, Chromium and Firefox by policy (the managed folder, and Firefox's Bookmarks policy) are found too, under the folder's name, such as "Contoso links, Edge", with that browser's switch; a policy change shows without a restart (#1)
- Bookmarks, people and mail no longer end up behind the web search after the Search page of Settings was opened while they were off; settings that ended up there move back once (#5)
- "Nothing found" no longer flashes while file results are still coming (#5)
- The regular expression switch in the search box is for the searches until the menu closes; whether searches are regular expressions at first stays a setting (#5)
- What Enter, Ctrl+Enter and the other keys do is in each result's tooltip instead of a line in the footer, which now keeps your account and the buttons while you search; how long a search took is off at first (#5)
- The Settings window opens on the screen and fits it, also on small screens; the descriptions of settings are in tooltips, as are the number of bookmarks per browser and how many files are ready to search (#5)

### AI
- Questions for an AI, off until you turn it on under Settings > AI: start a search with `?` (or a keyword of your own), press Enter, and the answer fills the menu where the results were, as it arrives: text, lists, tables, code, links and pictures from the web. Edit the question and press Enter again for a follow-up in the same conversation; Esc goes back
- Profiles for Anthropic (Claude Haiku 5.5 at first, Sonnet 5.5 or Opus 5.5 to pick), OpenAI, OpenRouter and any OpenAI-compatible endpoint such as Ollama, LM Studio or Azure OpenAI, with the API keys kept encrypted for your Windows account. Where the provider can search the web, a profile can let it, so links and pictures are real
- Nothing is sent while you type: only Enter on the question, or a click on the optional Ask row under ordinary results, sends it, and only to the profile in use
- The answer is the model's HTML with everything that could run, load a frame or send a form taken out, shown in a page with a strict content policy (pictures over https only, no scripts), in the menu's colors; links open in your browser

### Microsoft 365
- The Calendar switch now covers the panel beside the menu and the Today section; the Mail switch also covers the Unread mail section. Startline asks for no new permissions

### For IT departments
- New policies: CalendarPanel, Calendars (an organization's calendars, shown to everyone or as a default), SearchCurrencyRates, QuickActions and SearchPhoneNumbers; Sections takes Today, Mail and Actions
- AI policies: AiAssistant, AiKeyword, AiAskRow, AiProfiles (an organization's profiles), AiDefaultProfile, AiApiKey, AiOwnProfiles (keep people to the organization's profiles), AiWebSearch and AiProviders

## 0.0.2

Released 2026-11-14.

Search finds more and finds it better: a Best match first, stricter matching, bookmarks, a calculator, your clipboard history and quick switches, all in your language. The menu gets a Now playing card, a theme that follows Windows' light and dark mode, Mica that works on every Windows 11 PC, and an optional Microsoft 365 account for your calendar, colleagues and mail. Clicking the taskbar's search button now opens Startline's search and keeps it open, and the menu opens next to the taskbar, wherever it is.

### Start menu
- The menu opens where Windows' own Start menu would, in every look: against the taskbar on whichever edge it is (bottom, top, left or right), at its start or in its middle as the taskbar's alignment in Windows says, on the monitor whose taskbar or Start button you used. It follows the taskbar when it moves, its alignment changes, it hides itself, or monitors and display sizes change, without a restart
- Under Settings > Start menu, Position is now "Align to taskbar" or "Custom": Custom keeps the spot on the screen you pick, in every look, center of the screen included. If you had picked a spot before, it stays; if you never changed it, the menu now follows the taskbar
- A new policy, AlignToTaskbar, as a fixed setting or a default
- Now playing, on at first: what plays in Spotify, a browser or any player that tells Windows, with its cover, title, artist and app, play or pause, previous and next, and a switch between apps when several play. Out of sight when nothing plays; the cover can be switched off
- A new color theme, System, now the default for the Startline look: it follows Windows' light or dark mode for apps as soon as it changes, with a light and a dark theme you pick. Themes chosen before stay as they were
- Mica works on every Windows 11 PC: the menu paints it itself from your desktop picture, blurred and tinted, instead of a plain black or white sheet that hid the menu
- Scroll bars show while you scroll and whenever a list isn't at its top, and fade away at the top, as in Windows 11, instead of whenever the pointer is over the menu
- Only one copy of Startline runs per user session, however it's started; a second one opens the running one's menu and ends
- When Explorer restarts, after a crash or by hand, Startline's tray icon comes back, and the Start and search buttons of the new taskbar open Startline at once, even while Startline runs as administrator
- Clicking the search button or box on the taskbar opens Startline's search and keeps it open (#2), on every taskbar, without Windows Search starting underneath

### Search
- A Best match at the top: the one result whose name fits what you typed best, whatever its kind. It can be turned off, also by policy
- Stricter matching everywhere: a name is found by a piece of it, the start of a word, or the first letters of its words ("vsc" for Visual Studio Code), but no longer by letters scattered through it, so "wifi" doesn't find "Windows-Fotoanzeige"
- Web searches open your default browser with its own search engine, show that browser's icon, and their name is in your language. A fixed address is still there as a setting and a policy
- Newly installed apps show up within seconds, and uninstalled ones go, Store apps included
- Bookmarks, off until you turn them on: every profile's bookmarks from Chrome, Edge, Brave, Vivaldi, Opera, Helium and other Chromium browsers and from Firefox, with each site's own icon, only ever read and opening in the browser and profile they're from; your own bookmarks of web addresses, files, folders and commands, in folders, added in Settings or from a result's right-click menu; and your organization's
- A calculator, off until you turn it on: sums, conversions of length, weight, temperature, volume, data sizes and time, and dates such as today + 30 days. Enter copies the result
- Clipboard history, off until you turn it on: find what you copied by its words, from three letters on, and copy it again with Enter. At most three show in an ordinary search, below apps, settings and bookmarks; start with "clipboard" for more
- Do not disturb and switching the sound to another output join the Windows settings search can change; Wi-Fi and Bluetooth only show on PCs that have them; power actions in search get a switch of their own
- The keyboard hint under the results fits the result: Enter starts a Teams chat for a person, opens a message, copies a result or opens a bookmark

### Microsoft 365
- Optional and off until you turn it on: sign in with a work or school account on the new Microsoft 365 page of Settings, through Windows' own account sign-in
- Today's calendar beside the menu in the Windows 11 and Startline looks, with Join for online meetings, Accept, Tentative and Decline for invitations (also from a menu where an invitation is too narrow), and new events. It shows the last copy at once and offline
- People and mail in search: colleagues to chat with, call or mail, and your mail by subject, also for what you typed before the account was ready
- Startline asks Microsoft only for what's switched on, talks to nothing but Microsoft's sign-in and Graph, and signing out forgets everything. Where an organization has to approve Startline first, the page says so and copies the approval link

### For IT departments
- Policies for everything new: MediaControls, MediaCovers, ColorThemeLight, ColorThemeDark and System for ColorTheme, SearchBookmarks, BookmarksFromBrowsers, BookmarksLeftOut, Bookmarks, SearchCalculator, SearchClipboardHistory, SearchPowerActions and the Microsoft 365 ones
- An organization's own Microsoft 365 app registration and tenant can be given by Group Policy, when installing (M365CLIENTID and M365TENANTID for the MSI and setup.exe, kept by upgrades), or when building; Settings says which one is in use

## 0.0.1

### Start menu
- The first release: a Start menu for Windows 10 and 11 that the Start key and the Start button open instead of Windows's own, while Shift + Start still opens that one
- Pinned apps, files, folders, web addresses and programs with arguments, in sections of your own, plus Recent files, Most used and All apps
- Five looks: Windows 11, Windows 10, Windows 7, Windows XP, and Startline's own, which can sit anywhere on screen
- Presets that set a look in one go, colour presets or your own colours, and Mica behind the menu on Windows 11
- Start with Windows, on by default, and a tray icon that gives the Windows menu back when Startline quits

### Search
- Apps and settings answered as you type, and files from an index saved to disk, so search works from the first moment
- A search language: exact text, wildcards, words to leave out, file types, kinds, sizes, dates and regular expressions, listed behind the ? in the search box
- Filter chips for folders, documents, pictures and each file type in the results
- Files of the same name show the folder they're in
- Choose where search looks and what it never finds, which kinds of results show, in which order and how many
- Cut, Copy, Paste and Select all in every text box, by keyboard and on a right click, with the Windows clipboard

### Settings in the search
- Type what you want, such as "dark mode", "volume 40" or "bluetooth off", and change it right from the result: dozens of Windows switches and sliders

### Gentle on disks and networks
- Startline reads only the names, sizes and dates of files and folders, never what's in them
- The PC's own drives are indexed; network drives and USB drives each have a switch, off by default, and a disk in a USB enclosure counts as USB
- Reading runs in Windows's background mode, one folder at a time on hard disks, and waits while a full-screen app is in front and for the first ten minutes on battery
- After the first run, the saved index and Windows's change notices keep it fresh, without reading every drive again at each start
- Network shares are read at most once a day while the PC is idle, at most 20 folders a second, with no watch on the server

### Languages
- English, German and Italian, following the language Windows is shown in, or chosen in Settings

### For IT departments
- Every setting can be fixed or given as a default by Group Policy or the Registry, for the PC or one account, with ADMX templates and ADML in English, German and Italian
- Fixed settings show greyed out with "Managed by your organization", and running copies pick up changes within a minute
- An MSI and a setup.exe that install for the PC or one account, silently if you like, and a portable program

### Updates
- Updates from GitHub releases, checked at start and every 6 hours and installed the way Startline was installed, only when signed with Startline's key
