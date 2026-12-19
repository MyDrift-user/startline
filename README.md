<div align="center">

<img src="assets/logo.png" width="128" alt="Startline logo">

# Startline

**A Start menu for Windows that's yours to arrange, with search that answers as you type.**

Native, written in Rust, with no runtime to install.

[![CI](https://github.com/MyDrift-user/startline/actions/workflows/ci.yml/badge.svg)](https://github.com/MyDrift-user/startline/actions/workflows/ci.yml)
![Platform](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-4CA3FF)
![Rust](https://img.shields.io/badge/rust-2024-CE422B?logo=rust&logoColor=white)
![UI](https://img.shields.io/badge/UI-egui-4C6EF5)
![License](https://img.shields.io/badge/license-GPL--3.0-blue)
[![Release](https://img.shields.io/github/v/release/MyDrift-user/startline?include_prereleases&label=release)](../../releases)
[![Downloads](https://img.shields.io/github/downloads/MyDrift-user/startline/total)](../../releases)

**[📦 Download](../../releases)** &nbsp;|&nbsp; [Features](#-features) &nbsp;|&nbsp; [Install](#-install) &nbsp;|&nbsp; [For IT departments](#-ready-for-it-departments) &nbsp;|&nbsp; [Build](#%EF%B8%8F-build-from-source)

<img src="assets/screenshots/home-light.png" width="520" alt="Startline in light mode, with pinned apps and recent files">

| 🧮 Calculator and conversions | 🎵 Now playing |
|:---:|:---:|
| <img src="assets/screenshots/hero-calc.png" width="400" alt="60 W * 3 h worked out in kWh right in the search"> | <img src="assets/screenshots/hero-media.png" width="400" alt="Now playing card with cover, title and playback buttons"> |
| 🔖 **Bookmarks, your organization's too** | 👥 **Colleagues, one click from a Teams chat** |
| <img src="assets/screenshots/hero-bookmarks.png" width="400" alt="Bookmarks from Edge and the organization's Contoso links folder"> | <img src="assets/screenshots/hero-people.png" width="400" alt="People search with chat, call and mail buttons"> |
| 🎚️ **Settings you change from the result** | 📅 **Today's calendar beside the menu** |
| <img src="assets/screenshots/hero-settings.png" width="400" alt="Dark mode, Game Mode and power mode switches in the search results"> | <img src="assets/screenshots/hero-calendar.png" width="260" alt="Today's Microsoft 365 calendar with Join and Accept buttons"> |
| 💬 **Answers from an AI, right in the menu** | 🗓️ **Unread mail and today's events in the menu** |
| <img src="assets/screenshots/hero-ai.png" width="400" alt="An AI answer about the Eiffel Tower with a picture"> | <img src="assets/screenshots/hero-today.png" width="400" alt="The Unread mail and Today sections"> |
| 📱 **Quick actions** | 📞 **Phone numbers called through your phone** |
| <img src="assets/screenshots/hero-quick-actions.png" width="400" alt="Quick actions: Phone Link, Screenshot, Clipboard, Emoji, Cast and Lock"> | <img src="assets/screenshots/hero-phone.png" width="400" alt="A row that calls +41 44 668 18 00 through Phone Link"> |

</div>

**At a glance:** a Start menu in five looks (Windows 11, 10, 7, XP or Startline's own) that follows Windows' light and dark mode; search that answers as you type, with a Best match, files, apps, settings you can change right from the result, bookmarks with their site icons (your organization's too), a calculator with units, currencies, time zones and dates, your clipboard and phone numbers to call; questions for an AI; Now playing, quick actions, today's events and unread mail in the menu; an optional Microsoft 365 calendar, colleagues and mail, and calendars by their address; every setting manageable by Group Policy.

---

## ✨ Features

### 🪟 Takes over the Start key
While Startline runs, the Start key and the Start button open it instead of the Windows menu. **Shift + Start** still opens the Windows one, and quitting Startline from its tray icon gives everything back.

### ⚡ Search as you type
- Apps and settings are answered in the same frame as the key press
- Files come from an index that keeps every name in one block of memory, so a million files is one fast scan. It's saved to disk, so search works from the first moment, and kept fresh by watching for changes instead of reading every drive again at each start
- Filter chips for folders, documents, pictures and each file type in the results
- A search language: `"exact text"`, wildcards (`*.pdf`, `img_??.png`), `-word` to leave out, `ext:pdf,docx`, `kind:picture`, `size:>10mb`, `modified:today` or `date:2025-03`, and regular expressions with `re:` or `/…/`, or a switch that makes the whole search one. The `?` in the search box lists it all
- Choose where to search, with a switch each for the PC's own drives, network drives and USB drives, and what's never found: ready-made groups, hidden and system files, folders, file types and regular expressions
- Choose which kinds of results show, in which order and how many of each, and hide the parts of the search box you don't use
- A Best match at the top: the one result whose name fits what you typed best, whatever its kind, so Enter opens the folder or file you named even when apps come first
- A web search for what you typed, in your default browser with the search engine you set up there, or at a fixed address if you'd rather
- New apps show up in the list and search within seconds of being installed, and removed ones go

<img src="assets/screenshots/search-best-match.png" width="380" alt="Searching for lisbon: the Lisbon trip folder as Best match, then files with filter chips">&nbsp;<img src="assets/screenshots/home-dark.png" width="380" alt="The menu in dark mode">

### 🎚️ Settings right in the search
Type what you want and act on it from the result: "dark mode", "volume 40", "louder", "bluetooth off", "wlan aus". There are dozens of switches and sliders, from dark mode, Wi-Fi, Bluetooth, do not disturb, mute, volume and brightness to file extensions, hidden files, the clock's seconds, Game Mode and keeping the PC awake, each showing how it's set now. "audio output" or a device's name switches the sound to another output. Nothing changes until you act on the row.

<img src="assets/screenshots/settings-in-search.png" width="380" alt="Searching for mode: dark mode, Game Mode and power mode with their switches">

### 🧮 Answers
Each one has its own switch under **Settings > Search > Answers**:
- **Calculator** (off at first): sums like `12 * (3 + 4)`, `15% of 80` or `sqrt(2)`, number bases like `255 to hex`, conversions between hundreds of units with their prefixes like `5 km in mi`, `70 f to c`, `100 mph to km/h` or `60 W * 3 h to kWh` (by [fend](https://github.com/printfn/fend)), dates like `today + 1 month` and the time elsewhere like `time in tokyo` or `15:00 new york in zurich` (by [jiff](https://github.com/BurntSushi/jiff) and its time zone database). **Currencies** like `100 usd in chf` use the European Central Bank's daily rates for 30 currencies, read from ecb.europa.eu once a currency is asked for and kept for offline use; they have a switch of their own. Enter copies the result
- **Clipboard history** (off at first): what you copied, found by its words from three letters on, from Windows's own clipboard history when it's switched on in Windows. Enter copies it again. Start a search with "clipboard" to see more of it
- **Windows settings** and their pages by name in your language, and **power actions**: lock, sleep, sign out, restart and shut down, where restart and shut down ask you to press again. These were in search before and stay on

<img src="assets/screenshots/calculator.png" width="380" alt="The calculator working out 60 W * 3 h in kWh">&nbsp;<img src="assets/screenshots/calculator-more.png" width="380" alt="A currency, the time in another city, a date and a function, each answered in the search">

### 🔖 Bookmarks
Off until you turn it on under **Settings > Search > Bookmarks**. Then search also finds:
- Your browsers' bookmarks, from every profile of Chrome, Edge, Brave, Vivaldi, Opera, Helium and other Chromium browsers, and Firefox. They're only ever read, never written, read again when they change, and open in the browser and profile they came from. Choose which browsers and profiles count
- Your own bookmarks: web addresses, files, folders and commands, in folders, added in Settings or with **Add to bookmarks** on a result's right-click menu, where you can also change or remove them
- Bookmarks your organization adds with the Bookmarks policy, shown to you but not removable
- The managed folder an organization puts into the browsers by policy: Edge's ManagedFavorites, Chrome's, Brave's and Chromium's ManagedBookmarks, and Firefox's ManagedBookmarks and Bookmarks (Registry or policies.json), under the folder's own name. A policy change shows within seconds

Each browser bookmark shows its site's icon, read from what the browser already keeps on disk, never downloaded. Bookmarks take part in the Best match.

<img src="assets/screenshots/bookmarks.png" width="380" alt="Searching for contoso: the organization's Contoso links folder and bookmarks from Edge">

### 🎵 Now playing
On at first, under **Settings > Start menu**, where the cover can be switched off too. A small card above the footer (under the tiles in the Windows 10 look) with what's playing: cover, title, artist and app, play or pause, previous and next, and a button to switch between apps when several play. It uses Windows's own media controls, the ones the volume flyout shows, so Spotify, browsers and any player that tells Windows work without keys or signing in. It's out of sight when nothing plays.

<img src="assets/screenshots/now-playing.png" width="380" alt="The Windows 11 look in dark mode with Northern Lights by The Quiet Hours playing">

### 📅 Microsoft 365, if you want it
Off until you turn it on. Sign in with a work or school account on the **Microsoft 365** page of Settings, through Windows's own account sign-in, and switch on what you'd like:
- **Calendar** beside the menu in the Windows 11 and Startline looks: today's timeline with the time now, all-day events on top, the day before and after, **Join** for online meetings, Accept, Tentative and Decline for invitations, and new events. The last copy shows at once and offline. The menu's **Today** section shows the same day as a list
- **People** in search: colleagues from your organization, with Enter starting a Teams chat and buttons to call or mail them
- **Mail** in search, by subject, opening in Outlook on the web, and the newest unread messages in the menu's **Unread mail** section

Startline asks Microsoft only for what's switched on, and talks to nothing but Microsoft's sign-in and Microsoft Graph. Windows's account broker keeps the sign-in where it can; where it can't, Startline signs in through your browser and keeps the refresh token encrypted for your Windows account (DPAPI), never in plain text. Signing out forgets all of it, the broker's link to the account included. When your organization's sign-in rules (Conditional Access) stop a sign-in, the page says so, with Microsoft's reason in its tooltip. Where people may not approve apps themselves, an administrator approves Startline once, and organizations can use their own app registration (see **Microsoft 365 for admins** below).

<img src="assets/screenshots/calendar.png" width="420" alt="Today's calendar beside the Windows 11 look">&nbsp;<img src="assets/screenshots/people.png" width="420" alt="Searching for Sam: colleagues with chat, call and mail buttons">

### 🗓️ Today and your mail in the menu
Two sections, off until you switch them on under **Settings > Start menu**, placed and ordered like the others, in the Windows 11 and Startline looks:
- **Today**: the day's events as a list, all-day ones first, with **Join** for Teams, Zoom, Meet and Webex meetings. From your Microsoft 365 calendar and from any calendar you subscribe to
- **Unread mail**: the newest unread messages of your Microsoft 365 inbox, opening in Outlook on the web

<img src="assets/screenshots/today.png" width="380" alt="The Windows 11 look with the Unread mail and Today sections under the pinned apps">&nbsp;<img src="assets/screenshots/today-dark.png" width="380" alt="Startline's own look in dark mode with Unread mail and Today">

**Calendars by their address**, under **Settings > Start menu > Calendars**, with or without Microsoft 365: a published ICS calendar (`https://` or `webcal://`, such as a Google or Outlook calendar's secret address or a list of holidays) or a CalDAV calendar, which serves its events as one file (Radicale and most servers at their calendar's address, Nextcloud with `?export` at its end), with a user name and password if it needs them. Repeating events, moved and cancelled ones and time zones are worked out by the [icalendar](https://github.com/hoodie/icalendar-rs) and [rrule](https://github.com/fmeringdal/rust-rrule) crates. They show in Today and beside the menu, are read at most every 15 minutes while a calendar shows, and are kept encrypted for your Windows account so they show at once and offline. The password is kept in Windows Credential Manager, and sent only over https or to this PC. The calendar beside the menu has its own switch there, for those who'd rather have the calendar in the menu only.

<img src="assets/screenshots/calendars-settings.png" width="520" alt="Settings, Start menu page: the calendar beside the menu, a calendar subscribed to by its address, and the Quick actions to show">

### 📱 Quick actions and your phone
An optional **Quick actions** section (Settings > Start menu) puts one click on Phone Link, Mobile devices, a screenshot, the clipboard history, emoji, cast, project, Task Manager and lock; you pick which. Phone Link shows only where it's installed. A phone number typed into search, such as `044 123 45 67`, can be called on your phone through Phone Link. Organizations choose the actions with **QuickActions** and the calls with **SearchPhoneNumbers**.

<img src="assets/screenshots/quick-actions.png" width="380" alt="The Quick actions section under the pinned apps and recent files">&nbsp;<img src="assets/screenshots/phone-call.png" width="380" alt="A phone number typed into search, with a row to call it through Phone Link">

### 💬 Ask an AI
Off until you turn it on under **Settings > AI**. Start a search with `?` (the keyword is yours to change) and press Enter: the question goes to the AI profile in use, and the answer fills the menu where the results were, as it arrives, with formatting, tables, code, links and pictures. Change the question and press Enter again for a follow-up in the same conversation; Esc goes back. An optional **Ask** row at the end of ordinary results asks about any search when clicked.
- Profiles for **Anthropic** (Claude Haiku 5.5 at first; Sonnet 5.5 and Opus 5.5 to pick), **OpenAI**, **OpenRouter** and any **OpenAI-compatible** endpoint, such as Ollama, LM Studio or Azure OpenAI. API keys are kept in Windows Credential Manager, for your Windows account only, and sent only over https or to this PC. An endpoint of your organization's own (Azure OpenAI, API Management or any gateway that takes a Microsoft Entra token) can sign in with your Microsoft 365 account instead of a key. Where the provider searches the web itself (Anthropic's web search tool, OpenAI's web search, OpenRouter's web plugin), a profile can let it, so links are real; otherwise the model is told to use only addresses it's sure of
- Nothing is sent while you type, and nothing goes anywhere but the provider of the profile in use
- The answer is shown by WebView2, which comes with Windows. The model's HTML is cleaned by [ammonia](https://github.com/rust-ammonia/ammonia) first (no scripts, event attributes, frames, forms or `javascript:` links), and the page has a strict content policy on top that loads nothing at all. Pictures are links to them: a picture loads by itself, and its address could carry the conversation to whoever a web page the model read told it to send it to. Links open in your browser, never in the menu

<img src="assets/screenshots/ai-answer.png" width="380" alt="The answer to how tall the Eiffel Tower is: text, a picture, a table and links">&nbsp;<img src="assets/screenshots/ai-settings.png" width="520" alt="Settings, AI page with profiles for Claude, OpenAI and a model on this PC">

**AI for admins.** **AiAssistant** turns it on or off for everyone (Startline never contacts a provider while it's off), **AiProviders** ticks the providers allowed, **AiProfiles** adds the organization's profiles (`Name|Provider|Model|Address|web|entra`), **AiOwnProfiles** keeps people to the organization's profiles and **AiWebSearch** turns web search off. An organization never hands out a key: its profiles either take each person's own key, or, with `entra`, sign in to its own https endpoint with the person's Microsoft 365 account (a Microsoft Entra token for Azure AI services, or for another scope with `entra:api://contoso-ai/.default`, such as an API Management gateway that validates the token). The app registration in use needs the delegated permission for that API. The **AiApiKey** policy of 0.0.3 and before is no longer read: a key in it is readable by every account on the PC, so remove it and revoke the key.

### 🎨 Make it yours
- Five looks: Windows 11, Windows 10, Windows 7, Windows XP, or Startline's own, which you can place anywhere on screen
- Presets that set a look in one go: like Windows 11 Start, Startline's own, or compact. Each setting stays yours to change afterwards
- Mica behind the menu on Windows 11 (22H2 and later), with a lighter Mica through the search box and the selected item if you like
- English, German and Italian, following the language Windows is shown in, or chosen in Settings
- Colour presets (Stone, Graphite, Moss, Harbor, Clay, Black, Daylight and Paper), your own colours, or, from the start, a theme that follows Windows' light or dark mode with a light and a dark preset you pick
- Pin apps, files, folders, web addresses and programs with arguments, in the order you like
- Choose which sections the menu shows (Pinned, Recent files, Most used, All apps, Today, Unread mail, Quick actions) and how many
- Size, position, corners and transparency
- Start with Windows, on by default

| Windows 11 | Windows 10 | Windows 7 | Windows XP |
|:---:|:---:|:---:|:---:|
| <img src="assets/screenshots/look-windows11.png" width="200" alt="The Windows 11 look"> | <img src="assets/screenshots/look-windows10.png" width="200" alt="The Windows 10 look"> | <img src="assets/screenshots/look-windows7.png" width="200" alt="The Windows 7 look"> | <img src="assets/screenshots/look-windows-xp.png" width="200" alt="The Windows XP look"> |

| Mica on Windows 11 | Settings |
|:---:|:---:|
| <img src="assets/screenshots/mica.png" width="300" alt="Mica behind the Windows 11 look, tinted by the desktop picture"> | <img src="assets/screenshots/settings.png" width="520" alt="Startline's settings, Appearance page"> |

### 🏢 Ready for IT departments
Every setting can be fixed, or given as a default people can change, by **Group Policy** or straight in the Registry (`Software\Policies\Startline` and its `Recommended` subkey, under HKLM or HKCU), for computers or users. ADMX templates come with ADML in English, German and Italian. Pins and their sections, the layout and size, what the menu shows, how search behaves and whether updates install by themselves can all be deployed this way, without copying `start2.bin` around. Fixed settings show greyed out with a lock whose tooltip says "Managed by your organization", and running copies pick up changes within a minute. [`PolicyDefinitions/README.txt`](PolicyDefinitions/README.txt) lists every value.

**What it reads from disks.** Startline reads only the names, sizes and dates of files and folders, never what's in them. Out of the box it indexes the PC's own drives; network and USB drives are off. Reading runs in Windows's background mode, one folder at a time on hard disks, and waits while a full-screen app is in front and for the first ten minutes on battery. Disks in a USB enclosure count as USB drives. After the first run it trusts its saved index and Windows's change notices, and reads a drive again only when the search places change, Windows loses track, or the index is more than a day old. Network shares, when switched on, are read at most once a day while the PC is idle, at most 20 folders a second, with no watch on the server. The policies **SearchLocalDrives**, **SearchNetworkDrives** and **SearchUsbDrives** turn each kind on or off.

**Calendars, currencies and quick actions for admins.** **Calendars** gives an organization's calendars by their address (`Name|Address`), shown to everyone or as a default, **CalendarPanel** switches the panel beside the menu, and **Sections** takes `Today`, `Mail` and `Actions`. The calculator's currencies contact only ecb.europa.eu, and only once a currency is asked for; **SearchCurrencyRates** turns them off. **QuickActions** chooses the actions in the Quick actions section, and **SearchPhoneNumbers** the row that calls a number through Phone Link. The bookmarks an organization already puts into Edge, Chrome, Brave, Chromium and Firefox by their own policies are found in search as they are, with nothing more to set.

**Microsoft 365 for admins.** The account and each part have a policy: **M365Account**, **M365Calendar**, **M365People** and **M365Mail**, all off unless set. Startline asks for the delegated Graph permissions User.Read, plus User.ReadBasic.All for people, Calendars.ReadWrite for the calendar and Mail.ReadBasic for mail, only for what's on.
- *Approving Startline.* Where people may not approve apps themselves, Startline tells them so and copies a link for you. As an administrator, open `https://login.microsoftonline.com/<tenant>/adminconsent?client_id=<client ID>`, or approve Startline under Enterprise applications in the Entra admin center.
- *Your own app registration.* Register a public client in Entra ID with the settings below (single tenant is fine for your own), and give Startline its application (client) ID, and your tenant's ID or domain so only your accounts can sign in.
- *No secrets anywhere.* Startline is a public client: no client secret or certificate exists, in the program, the installer or a policy. Sign-in is Windows's account broker (WAM) first, then the browser with an authorization code and PKCE on a loopback address. Tokens live in the broker, or as a refresh token encrypted with DPAPI for the Windows account; API keys and calendar passwords in Credential Manager.

*The app registration's settings* (Startline's own built-in one, and any of yours):
| Setting | Value |
|---|---|
| Supported account types | Accounts in any organizational directory (multitenant) for Startline's own; your directory only for yours |
| Platform | **Mobile and desktop applications** |
| Redirect URIs | `ms-appx-web://Microsoft.AAD.BrokerPlugin/<client ID>` (the account broker) and `http://localhost` (the browser; any port) |
| Allow public client flows | **Yes** (Authentication > Advanced settings) |
| Client secrets and certificates | **None** |
| API permissions | Microsoft Graph, delegated: `User.Read`, `User.ReadBasic.All`, `Calendars.ReadWrite`, `Mail.ReadBasic`; `offline_access` is asked for at sign-in. Each is asked for only once its feature is on. For an AI gateway with `entra`, its API's delegated permission too |
| Implicit grant, front-channel logout | Off |

The built-in ID is one constant, `STARTLINE_CLIENT_ID` in `src/m365.rs` (or `STARTLINE_M365_CLIENT_ID` when building), empty until Startline's own registration exists.

*Where the app registration comes from.* For the client ID and the tenant each on its own: a **fixed policy** wins and locks the box in Settings; otherwise **what the person entered** in Settings > Microsoft 365 > Advanced, or the policy's default if they didn't; then **the installer**; then **the build**. Changing it signs the account out first. `startline.exe --m365-source` prints which one is in use.
1. **Group Policy**: **M365ClientId** and **M365TenantId**, fixed or as defaults, under Startline > Microsoft 365.
2. **When installing**, for this PC or one account:
   ```bat
   msiexec /i startline-v0.0.3-windows-x64.msi /qn ALLUSERS=1 M365CLIENTID=<client ID> M365TENANTID=<tenant>
   startline-v0.0.3-windows-x64-setup.exe /VERYSILENT /ALLUSERS /M365CLIENTID=<client ID> /M365TENANTID=<tenant>
   ```
   They're written to Startline's own key, `HKLM\Software\Startline` for this PC or `HKCU\Software\Startline` for one account (values `M365ClientId` and `M365TenantId`). An upgrade that doesn't give them again keeps them, and uninstalling removes them.
3. **When building**: set `STARTLINE_M365_CLIENT_ID` and `STARTLINE_M365_TENANT_ID` before `cargo build`, or build ready installers with your own registration:
   ```powershell
   installer\windows\package.ps1 -M365ClientId <client ID> -M365TenantId <tenant>
   ```
   The release workflow builds them in from the repository variables `STARTLINE_M365_CLIENT_ID` and `STARTLINE_M365_TENANT_ID` when they're set, and without them when they're not.

## ⌨️ Keyboard

| Keys | Action |
|---|---|
| `Start` | Open or close Startline |
| `Shift + Start` | The Windows Start menu |
| Just type | Search right away |
| `Enter` | Open, or apply a setting |
| `Ctrl + Enter` | Run as administrator |
| `Shift + Enter` | Show in its folder |
| `Down`, then `Left` and `Right` | Change a selected setting |
| `.pdf` | Only one kind of file |
| `Esc` | Clear, go back, then close |

---

## 📦 Install

Download what you need from **[Releases](../../releases)**, for Windows 10 or 11 (x64):

| File | What it is |
|---|---|
| `startline-v<version>-windows-x64-setup.exe` | Installer, for this PC or just your account |
| `startline-v<version>-windows-x64.msi` | MSI installer with a setup wizard, or silent for managed deployment |
| `startline-v<version>-windows-x64-portable.exe` | Portable, runs without installing |
| `startline-v<version>-windows-x64.zip` | The same portable program, zipped |
| `startline-v<version>-policy-definitions.zip` | Group Policy templates |

Both installers can install for this PC or for just your account. To install without any screens, here for version 0.0.3:

```bat
:: For this PC, from an administrator prompt. The folder is optional.
msiexec /i startline-v0.0.3-windows-x64.msi /qn ALLUSERS=1 APPLICATIONFOLDER="D:\Apps\Startline"
startline-v0.0.3-windows-x64-setup.exe /VERYSILENT /ALLUSERS /DIR="D:\Apps\Startline"

:: For one account, without admin rights.
msiexec /i startline-v0.0.3-windows-x64.msi /qn ALLUSERS=2 MSIINSTALLPERUSER=1
startline-v0.0.3-windows-x64-setup.exe /VERYSILENT /CURRENTUSER
```

Nothing is signed by a known publisher, so SmartScreen may show a warning. Uninstalling closes Startline and removes its Start with Windows entry.

## 🔄 Updates

Startline looks for a new release 90 seconds after it starts and every 6 hours, and installs it by itself unless you turn that off under **Settings > About & updates**, which also shows the version and lets you check by hand. As Startline is always running, it closes and starts again with the new version, only while neither the menu nor the settings window is open:

| Installed as | How updates land |
|---|---|
| For one account (MSI or `setup.exe`) | Installed silently, then Startline starts again |
| For this PC (MSI or `setup.exe`) | A scheduled task, `Startline Updater`, installs it as SYSTEM within the hour and starts Startline again for everyone who had it running. No admin prompts. The install folder is locked so only administrators can change it |
| Portable | Replaces its own file and starts the new one |

Every release lists its files' checksums in `latest.json`, signed in `latest.json.sig`. Startline checks that signature against a key built into it, and refuses anything that doesn't match. Administrators can fix automatic updates on or off with the **AutomaticUpdates** policy, or stop Startline looking for updates at all with **CheckForUpdates**. `startline.exe --update-now` does an update check from a script, and what happened is logged to `update.log` in the settings folder.

## ⚙️ Settings and data

Settings, the app list, the search index and the update log are in `%LOCALAPPDATA%\Startline\`. Settings are a JSON file, `config.json`, and survive updates.

## 🛠️ Build from source

You need [Rust](https://rustup.rs).

```sh
cargo build --release
```

The program ends up in `target/release/startline.exe`. Its icon and version need a resource compiler: `rc.exe` from the Windows SDK with MSVC, or `windres` (in MSYS2) on the PATH with the GNU toolchain. With the `x86_64-pc-windows-gnu` toolchain, the `windows` crate needs a working `dlltool`, for example MSYS2's, set with `-C dlltool=...` in `.cargo/config.toml`. The MSVC toolchain needs nothing extra.

`assets/make-assets.ps1` draws the logo, the icon and the installer's pictures from the same shape as the app's icon.

## 🚀 Releasing

Every push is built and tested by the CI workflow, which also checks that `PolicyDefinitions` matches what the program writes with `startline.exe --write-policy-templates PolicyDefinitions`. Releases only start by hand:

1. Raise `version` in `Cargo.toml`, add a `## <version>` section to [`CHANGELOG.md`](CHANGELOG.md) saying what changed for people, and push. A version can't change once it's released, because updates go by the number. The section becomes the release notes, and the workflow stops before building when it's missing.
2. Go to **Actions > Release > Run workflow**. Turning off **Publish** only builds and tests, leaving the files on the run.

Publishing waits for an approval on GitHub, as the signing key is a secret of the protected `release` environment. If that key is lost or leaks, a release signed with the offline backup key can still reach every copy, and replace it.

The workflow builds and tests the program, builds every download, checks that both installers install and uninstall (for this PC, for one account and into a chosen folder) and that the MSI upgrades the published release. It then updates every kind of install from this version to a newer test build, through the real installers and the real SYSTEM task, signed with a throwaway key, and checks that bad signatures, changed files and the update policies stop it. Last, it signs the update list, checks the program accepts it, tags `v<version>` and publishes a GitHub Release.

## 🗺️ Project layout

```
src/
  main.rs                 entry point and the app's icon
  ui.rs, popup.rs         the window and how it opens and closes
  home.rs, classic.rs     the Start menu, in Startline's look and the older Windows looks
  search.rs, search_page.rs, matching.rs   search and its results
  index.rs, scope.rs      the file index and where it looks
  apps.rs, icons.rs       installed apps and their icons
  intent.rs, settings.rs, actions.rs   settings you can change from a search
  providers.rs, quick.rs, calc.rs, rates.rs   where results come from, and the quick actions: calculator (fend, jiff) with its exchange rates, clipboard, sound outputs
  today.rs, calendars.rs  the Today and Unread mail sections, and calendars subscribed to by their address (icalendar, rrule)
  ai.rs, ai_view.rs, ai_page.rs   questions for an AI: profiles and providers, the answer page in WebView2 (wry, ammonia), and its Settings page
  shortcuts.rs            the Quick actions section, and phone numbers to call
  bookmarks.rs, bookmarks_page.rs, favicons.rs, sqlite.rs   bookmarks: the browsers' (Firefox's through Windows's own SQLite) with their sites' icons, and your own
  media.rs, now_playing.rs   what's playing, through Windows's media controls, and its card
  mica.rs                 Mica, painted from the desktop picture
  system.rs, platform.rs  the Start key, tray icon and Windows calls
  customize.rs, pins_page.rs, setting_list.rs, widgets.rs, styles.rs   Settings and the looks
  config.rs               what's saved
  i18n/                   English, German and Italian, with the house style and glossary in its README
  policy*.rs              Group Policy: the list, reading it, the templates and admin guide, and their tests
  update.rs               signed updates from GitHub releases
build.rs                  puts the icon and version into startline.exe
PolicyDefinitions/        ADMX / ADML templates
assets/                   logo, icon, screenshots and the script that draws them
installer/windows/        setup.exe (Inno Setup) and MSI (WiX) definitions, packaging, and the installer and update tests
```

## 📄 License

Copyright (C) 2026 MyDrift. Startline is free software, released under the [GNU General Public License v3.0](LICENSE).

---

<div align="center">
<sub>Made with 🦀 Rust and <a href="https://github.com/emilk/egui">egui</a>.</sub>
</div>
