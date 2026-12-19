Startline: guide for administrators
===================================

Everything that can be set in Startline's settings can also be set by Group Policy or straight in the Registry, for
the whole PC or for one account: the look, the language, the pinned apps and their sections, the layout and size of
the menu, what it shows, and how search behaves. That makes Startline a way to deploy a Start menu without the usual
tricks, such as copying start2.bin into profiles or importing layout XML: write the values below and every Startline
picks them up, including copies that are already running.

This file is written by Startline from its own list of policies, together with the templates next to it. To write
them all again:
    startline.exe --write-policy-templates <folder>


INSTALLING THE TEMPLATES
Copy Startline.admx to C:\Windows\PolicyDefinitions, and the language folders you need (en-US, de-DE, it-IT) with
their Startline.adml to the folders of the same name under it. For a domain, copy them to the same places in the
Central Store (\\<domain>\SYSVOL\<domain>\Policies\PolicyDefinitions). The editor shows Startline under
Administrative Templates, both under Computer Configuration and under User Configuration.


FIXED SETTINGS AND DEFAULTS
Each setting comes twice:
  Startline                          A fixed setting. It always applies. People see it greyed out in Settings with
                                     "Managed by your organization", and can't change it. Removing the policy brings
                                     back what they had chosen before.
  Startline > Defaults people        A default. It applies until the person changes that setting themselves, and from
  can change                         then on their own choice stays, even if the default changes later.
Where both are set, the fixed one wins. Where the computer and the account both set one, the computer's wins.

Some policies aren't settings but limits on what people can do (the commands, the right-click options and the
Windows settings search can change). They can only be fixed.

Startline reads the policies when it starts and every half minute while it runs, so a gpupdate or a script's change
reaches running copies within a minute.


THE REGISTRY
For Group Policy Preferences, Intune or scripts, write the values yourself:
  Fixed:      HKLM\Software\Policies\Startline             (the whole PC)
              HKCU\Software\Policies\Startline             (one account)
  Defaults:   HKLM\Software\Policies\Startline\Recommended
              HKCU\Software\Policies\Startline\Recommended
Switches and numbers are REG_DWORD, text is REG_SZ (REG_EXPAND_SZ works too). A list is a REG_DWORD of 1 under the
list's name, with its items as REG_SZ values named 1, 2, 3 and so on in a subkey of the same name. A list with the
REG_DWORD of 1 and no items is an empty list. Tick boxes are REG_DWORD values named Allow_<item>, 0 or 1.

For example, a Start menu with two sections of pins, the Startline look, search at the top and German text, fixed
for everyone on the PC:

    reg add HKLM\Software\Policies\Startline /v Experience /t REG_SZ /d Startline /f
    reg add HKLM\Software\Policies\Startline /v Language /t REG_SZ /d de /f
    reg add HKLM\Software\Policies\Startline /v SearchAtBottom /t REG_DWORD /d 0 /f
    reg add HKLM\Software\Policies\Startline /v PinnedApps /t REG_DWORD /d 1 /f
    reg add HKLM\Software\Policies\Startline\PinnedApps /v 1 /t REG_SZ /d "Office|Word|C:\Program Files\Microsoft Office\root\Office16\WINWORD.EXE" /f
    reg add HKLM\Software\Policies\Startline\PinnedApps /v 2 /t REG_SZ /d "Office|Intranet|https://intranet.example.com" /f
    reg add HKLM\Software\Policies\Startline\PinnedApps /v 3 /t REG_SZ /d "Tools|Explorer|app:Microsoft.Windows.Explorer" /f

The same under ...\Startline\Recommended makes them the starting point, which people can then rearrange.

Pinned apps are written Section|Name|Target or Section|Name|Target|Arguments. The target is a file, folder, program or
web address, or app:<ID> for an app installed from the Store or with an Application User Model ID. Environment
variables such as %USERPROFILE% and %ProgramFiles% work in targets and arguments.


WHAT STARTLINE READS FROM DISKS
Startline reads only the names, sizes and dates of files and folders, never what's in them. Out of the box it indexes
the PC's own drives; network drives and USB drives are off. Its reading runs in Windows's background mode, so its disk
reads come after everyone else's: one folder at a time on hard disks, a few at once on SSDs, and it waits while a
full-screen app is in front and for the first ten minutes on battery. After the first run it trusts its saved index and Windows's change
notices, and reads a drive again only when the search places or rules change, Windows reports it lost track, or the
saved index is more than a day old.
Network shares, when switched on, are read at most once a day, only after the PC has been idle for five minutes, one
folder at a time and at most 20 folders a second, with no change watch on the server. \\server\share places people add
by hand count as network shares.
Each kind has its own policy, fixed or as a default:
  SearchLocalDrives     the PC's own drives (on unless set)
  SearchNetworkDrives   network drives and shares (off unless set)
  SearchUsbDrives       USB sticks, disks and memory cards (off unless set)
A hard disk or SSD in a USB enclosure counts as a USB drive, by the bus it's on. A kind that is off is never read or watched; search still finds apps and settings.


SEARCH
The search policies are under Startline > Search, in four parts:
  Where to search   the places, and whether local, network and USB drives are indexed.
  Never found       what search never shows: six ready-made groups (SearchSkipAppData, SearchSkipWindows,
                    SearchSkipDeveloperFiles, SearchSkipCloudFolders, SearchSkipTempFiles, SearchSkipProgramParts),
                    hidden files, system files, and lists of folders, folder names, file types and regular
                    expressions. Fixed, the lists add to what people leave out themselves: they see your items with a
                    lock and can't remove them, but can still add their own.
  Results           which kinds of results show, in what order and how many of each (SearchResults: Apps, Settings,
                    Files, People, Mail, Web, one per line; a kind left out is never shown), the Best match at the top
                    (SearchBestMatch), and how they look.
  Search box        regular expression mode, and which parts of the search box and results show.
Web searches go to the default browser and the search engine set up there, so Startline picks no engine. To send them
to one fixed address instead, enable SearchWebUseAddress and set SearchWebAddress. That address is also used when the
default browser isn't one Startline knows how to ask (Chromium browsers such as Chrome, Edge, Brave, Vivaldi and Opera,
and Firefox and its forks).
SearchSkipPatterns are regular expressions matched against the whole path, whatever the case. A file or folder that
matches is never found, nor anything in a folder that matches. For example:
    \\Payroll(\\|$)                    the Payroll folder and everything in it, wherever it is
    \.(key|pem|pfx)$                   key and certificate files
    ^C:\\Users\\[^\\]+\\Secret(\\|$)   a Secret folder at the top of anyone's home folder
A pattern that isn't valid is ignored. People see theirs marked in Settings.

What people can type in the search box: words (all of them have to be in the name, or name a folder it's in),
"exact text", wildcards (*.pdf, img_??.png), -word to leave out, ext:pdf,docx, kind:folder, document, picture, video,
music, archive, code or app, size:>10mb, size:<1k, size:1mb..1gb, modified:today, yesterday, week, month, year, 2025,
2025-03, >2026-01-01 or <2026-01-01 (date: the same), and regular expressions with re:pattern or /pattern/.


MICROSOFT 365
People can sign in with a work or school account for a calendar beside the menu and for people and mail in search.
All of it is off until someone turns it on, and each part has its own policy under Startline > Microsoft 365:
  M365Account     the account itself. Disabled, no one can sign in and Startline never contacts Microsoft.
  M365Calendar    today's calendar beside the menu (Windows 11 and Startline looks), asks for Calendars.ReadWrite.
  M365People      colleagues in search, to chat with in Teams, call or mail, asks for User.ReadBasic.All.
  M365Mail        the person's mail in search, by subject, asks for Mail.ReadBasic.
Startline always asks for User.Read, and otherwise only for what is switched on. It signs in through Windows's account
broker, so Windows keeps the tokens and Startline only the account's id; where the broker isn't there, through the
browser, with the refresh token encrypted for the Windows account. It talks to Microsoft's sign-in and to Microsoft
Graph and nowhere else, and sends no telemetry. Signing out deletes the account's id, its tokens and the cached calendar.

Approving Startline. Where people may not agree to apps themselves, they see a message with a link to send you. As a
Global or Application Administrator, open
    https://login.microsoftonline.com/<your tenant>/adminconsent?client_id=<client ID>
and approve the permissions for the organization. Or approve Startline under Enterprise applications in the Entra
admin center.

Your own app registration. To use your own instead of the one built into Startline, register a single-tenant public
client in Entra ID: platform Mobile and desktop applications, with the redirect URIs http://localhost and
ms-appx-web://Microsoft.AAD.BrokerPlugin/<client ID>, "Allow public client flows" on, and the delegated Microsoft Graph
permissions User.Read, User.ReadBasic.All, Calendars.ReadWrite and Mail.ReadBasic. Then give Startline its application
(client) ID, and your tenant's ID or domain so that only your accounts can sign in, in any of three ways. Where more
than one is set, a fixed policy wins and locks the box in Settings, then what the person entered in Settings >
Microsoft 365 > Advanced (or the policy's default if they entered nothing), then the installer, then the build. There
is no client secret anywhere: Startline is a public client, with no secret or certificate in the program, the
installer or any policy.
  Group Policy    M365ClientId and M365TenantId, fixed or as defaults.
  Settings        Microsoft 365 > Advanced, for one account, unless a fixed policy sets them.
  The installer   msiexec /i <msi> M365CLIENTID=<client ID> M365TENANTID=<tenant>, or setup.exe /M365CLIENTID=<client ID>
                  /M365TENANTID=<tenant>. Written to HKLM\Software\Startline for this PC or HKCU\Software\Startline for
                  one account, kept by upgrades that don't give them again, removed on uninstall.
  The build       STARTLINE_M365_CLIENT_ID and STARTLINE_M365_TENANT_ID when building, or
                  installer\windows\package.ps1 -M365ClientId <client ID> -M365TenantId <tenant>.
startline.exe --m365-source prints which one is in use. With none of them set, Microsoft 365 shows "No app
registration" until one is entered.

Conditional Access. When the organization's sign-in rules stop a sign-in (a device that isn't compliant or joined, a
place or app that isn't allowed, an account not assigned to the app), Settings shows "Blocked by your organization's
sign-in rules" with Microsoft's reason in its tooltip. Multifactor authentication and other interactive challenges
just ask the person to sign in again.

AI without shared keys. The AiApiKey policy of Startline 0.0.3 and before is no longer read, and is not in these
templates any more: a key in it was readable by every account on the PC. Remove the value from
Software\Policies\Startline (HKLM and HKCU) and revoke the key at its provider; Startline writes a warning to its log
while it's still there. Instead, give the organization's AiProfiles the entra sign, so they sign in to the
organization's own https endpoint or gateway (Azure OpenAI, API Management, any that validates a Microsoft Entra
token) with the person's Microsoft 365 account, or let each person enter their own key, which Startline keeps in
Windows Credential Manager.

EVERY VALUE
===========
The same names work under Software\Policies\Startline (fixed) and under Software\Policies\Startline\Recommended
(defaults people can change). Values marked [fixed only] can't be defaults.

APPEARANCE
----------
Experience
    Look
    REG_SZ, one of: Windows11, Windows10, Windows7, WindowsXp, Startline
    Which look the Start menu, search and the settings window use.
Language
    Language
    REG_SZ, one of: system, en, de, it
    The language Startline shows its text in: system follows the language Windows is shown in when it's English, German or Italian, and uses English otherwise.
TextAndIconSize
    Text and icon size
    REG_DWORD, 80 to 150 (percent)
    In percent. The settings window offers 90 (small), 100 (normal) and 115 (large).
Mica
    Mica behind the Start menu
    REG_DWORD, 1 on, 0 off
    Windows 11's Mica material behind the Start menu, tinted by the desktop picture, instead of frosted glass. Windows 11 version 22H2 and later; older Windows ignores it. For the Windows 11 and Startline looks.
MicaLight
    Lighter Mica through the search box and the selected item
    REG_DWORD, 1 on, 0 off
    With Mica on, lets a lighter shade of it through the search box and the selected item instead of covering them.
ColorTheme
    Color theme
    REG_SZ, one of: System, Stone, Graphite, Moss, Harbor, Clay, Black, Daylight, Paper
    System follows Windows' light or dark mode for apps with the themes of ColorThemeLight and ColorThemeDark, and switches as soon as it changes. Only the Startline look uses this.
ColorThemeLight
    Color theme in light mode
    REG_SZ, one of: Stone, Graphite, Moss, Harbor, Clay, Black, Daylight, Paper
    The theme the System color theme uses while Windows is in light mode. Only the Startline look uses this.
ColorThemeDark
    Color theme in dark mode
    REG_SZ, one of: Stone, Graphite, Moss, Harbor, Clay, Black, Daylight, Paper
    The theme the System color theme uses while Windows is in dark mode. Only the Startline look uses this.
Color_Background
    Background color
    REG_SZ, #RRGGBB
    Written as #RRGGBB. Replaces this color of the theme. Only the Startline look uses this.
Color_Panels
    Panel color
    REG_SZ, #RRGGBB
    Written as #RRGGBB. Replaces this color of the theme. Only the Startline look uses this.
Color_Text
    Text color
    REG_SZ, #RRGGBB
    Written as #RRGGBB. Replaces this color of the theme. Only the Startline look uses this.
Color_QuietText
    Quiet text color
    REG_SZ, #RRGGBB
    Written as #RRGGBB. Replaces this color of the theme. Only the Startline look uses this.
Color_Accent
    Accent color
    REG_SZ, #RRGGBB
    Written as #RRGGBB. Replaces this color of the theme. Only the Startline look uses this.
Corners
    Window corners
    REG_SZ, one of: Round, Slight, Square
    Only the Startline look uses this.
FrostedGlass
    Frosted glass
    REG_DWORD, 1 on, 0 off
    Blurs what's behind the menu. Only the Startline look uses this.
Opacity
    How solid the menu is
    REG_DWORD, 50 to 100 (percent)
    In percent, from 50 (most see-through) to 100 (solid). Only the Startline look uses this.

START MENU
----------
Sections
    What the Start menu shows
    list: REG_DWORD 1, its items in a subkey of the same name
    One per line, in the order they should appear: Pinned, Recent, Frequent, AllApps, Today, Mail, Actions. Any left out are hidden. Today is the day's events from the Microsoft 365 calendar and the Calendars policy; Mail is the unread mail of the Microsoft 365 inbox and needs M365Mail. Today and Mail show in the Windows 11 and Startline looks.
QuickActions
    Quick actions
    list: REG_DWORD 1, its items in a subkey of the same name
    The actions of the Quick actions section, one per line in their order: phone (Phone Link), mobile (Mobile devices in Settings), screenshot, clipboard (the clipboard history), emoji, cast, project, taskmgr (Task Manager), lock. Phone Link shows only where it's installed. The section itself is switched on with Sections.
CalendarPanel
    Calendar beside the menu
    REG_DWORD, 1 on, 0 off
    A day's timeline in a panel beside the menu, in the Windows 11 and Startline looks, with the Microsoft 365 calendar and the subscribed calendars. Shown only while there's a calendar. On unless set.
Calendars
    Calendars
    list: REG_DWORD 1, its items in a subkey of the same name; fixed, they're added to people's own
    One per line: Name|Address or Name|Address|User name. The address of a calendar file (https:// or webcal://, such as a published ICS calendar or a list of holidays) or of a CalDAV calendar that serves its events as one file. Read at most every 15 minutes while a calendar is shown, and kept encrypted for offline use. Passwords can't be given by policy. As a fixed setting they're shown to everyone and can't be removed; as a default they're the calendars people start with.
RecentCount
    Number of recent files
    REG_DWORD, 2 to 20
FrequentCount
    Number of most-used items
    REG_DWORD, 2 to 20
SearchAtBottom
    Search bar at the bottom
    REG_DWORD, 1 on, 0 off
    Only the Startline look uses this.
Columns
    Pinned apps per row
    REG_DWORD, 3 to 12
    Only the Startline look uses this.
TileSize
    Pinned app size
    REG_DWORD, 52 to 132
    Only the Startline look uses this.
ShowLabels
    Names under pinned apps
    REG_DWORD, 1 on, 0 off
    Only the Startline look uses this.
CompactRows
    Compact lists
    REG_DWORD, 1 on, 0 off
    Only the Startline look uses this.
MediaControls
    Now playing
    REG_DWORD, 1 on, 0 off
    A small card with what's playing, through Windows' own media controls: the title, artist and app, play or pause, previous and next, and a switch between apps when several play. Works with Spotify, browsers and any player that tells Windows, with no sign-in. Hidden while nothing plays.
MediaCovers
    Covers in Now playing
    REG_DWORD, 1 on, 0 off
    The album or video picture beside what's playing.
AlignToTaskbar
    Align to the taskbar
    REG_DWORD, 1 on, 0 off
    Opens the menu where Windows' own Start menu would be: against the taskbar on whichever edge of the monitor it is, at its start or its middle as the taskbar's alignment in Windows says, and following it when it moves. Without that setting, Windows 11 centers it and older Windows puts it at the start. Disabled, HorizontalPosition and VerticalPosition place it. On unless set.
HorizontalPosition
    Where it opens across the screen
    REG_SZ, one of: Left, Center, Right, FollowStart
    Used while AlignToTaskbar is disabled, in every look.
VerticalPosition
    Where it opens up and down the screen
    REG_SZ, one of: Top, Middle, Bottom
    Used while AlignToTaskbar is disabled, in every look.
Margin
    Gap from the screen edge
    REG_DWORD, 0 to 80
    The gap between the menu and the edge of the screen, or the taskbar, in the Startline look; and from the edge of the screen in every look while AlignToTaskbar is disabled.
Width
    Menu width
    REG_DWORD, 420 to 1200
    Only the Startline look uses this.
Height
    Menu height
    REG_DWORD, 420 to 1100
    Only the Startline look uses this.

PINNED APPS
-----------
PinnedApps
    Pinned apps
    list: REG_DWORD 1, its items in a subkey of the same name
    One per line: Section|Name|Target or Section|Name|Target|Arguments. Target is a file, folder, program or web address, or app:ID for an installed app. Environment variables such as %USERPROFILE% work. As a fixed setting this replaces the person's pins and stops them changing pins; as a default it's the pins they start with.

SEARCH: WHERE TO SEARCH
-----------------------
SearchFolders
    Folders to search
    list: REG_DWORD 1, its items in a subkey of the same name
    One folder or drive per line. Environment variables such as %USERPROFILE% work. This replaces the person's own places.
SearchLocalDrives
    Index local drives
    REG_DWORD, 1 on, 0 off
    Names and dates of files and folders on this PC's own drives, read gently and kept up to date as they change.
SearchNetworkDrives
    Index network drives
    REG_DWORD, 1 on, 0 off
    Network drives and shares, including \\server\share places added by hand. Read at most once a day while the PC is idle, one folder at a time, with no watch on the server.
SearchUsbDrives
    Index USB drives
    REG_DWORD, 1 on, 0 off
    USB sticks, disks and memory cards, as they get plugged in.

SEARCH: NEVER FOUND
-------------------
SearchSkipFolders
    Folders never found
    list: REG_DWORD 1, its items in a subkey of the same name; fixed, they're added to people's own
    One folder per line, such as %USERPROFILE%\AppData. Everything inside is never found either.
SearchSkipFolderNames
    Folder names never found
    list: REG_DWORD 1, its items in a subkey of the same name; fixed, they're added to people's own
    One name per line. A folder with this name is never found, nor anything in it, wherever it is.
SearchSkipFileTypes
    File types never found
    list: REG_DWORD 1, its items in a subkey of the same name; fixed, they're added to people's own
    One per line, such as .iso.
SearchSkipPatterns
    Paths never found (regular expressions)
    list: REG_DWORD 1, its items in a subkey of the same name; fixed, they're added to people's own
    One regular expression per line, matched against the whole path whatever the case. A file or folder that matches is never found, nor anything in a folder that matches. For example \\Payroll(\\|$) or \.(key|pem|pfx)$. A pattern that isn't valid is ignored.
SearchSkipHidden
    Hidden files and folders are never found
    REG_DWORD, 1 on, 0 off
    Things Windows keeps out of sight. Disabled finds them.
SearchSkipSystem
    System files are never found
    REG_DWORD, 1 on, 0 off
    Files and folders Windows marks as part of the system, such as desktop.ini. Disabled finds them.
SearchSkipAppData
    Never found: App data
    REG_DWORD, 1 on, 0 off
    Settings and caches programs keep in AppData. Enabled never finds them, disabled always finds them.
SearchSkipWindows
    Never found: Windows and installed programs
    REG_DWORD, 1 on, 0 off
    Windows, Program Files and other system folders. Enabled never finds them, disabled always finds them.
SearchSkipDeveloperFiles
    Never found: Developer clutter
    REG_DWORD, 1 on, 0 off
    node_modules, .git, build output and similar. Enabled never finds them, disabled always finds them.
SearchSkipCloudFolders
    Never found: Cloud folders
    REG_DWORD, 1 on, 0 off
    OneDrive, Dropbox and Google Drive folders. Enabled never finds them, disabled always finds them.
SearchSkipTempFiles
    Never found: Temporary and log files
    REG_DWORD, 1 on, 0 off
    Leftovers such as .tmp, .log and .bak. Enabled never finds them, disabled always finds them.
SearchSkipProgramParts
    Never found: Program parts
    REG_DWORD, 1 on, 0 off
    Files you never open yourself, such as .dll and .sys. Enabled never finds them, disabled always finds them.

SEARCH: RESULTS
---------------
SearchResults
    Kinds of results
    list: REG_DWORD 1, its items in a subkey of the same name
    One per line, first to last: Apps, Settings, Bookmarks, Actions, Files, People, Mail, Web. A kind left out is never shown. Actions are the answers: the calculator, clipboard history, sound outputs and phone numbers to call. Bookmarks also need SearchBookmarks, People and Mail their Microsoft 365 policies.
SearchMaxApps
    Most apps shown in the results
    REG_DWORD, 1 to 30
SearchMaxSettings
    Most settings shown in the results
    REG_DWORD, 1 to 30
SearchMaxFiles
    Most files shown in the results
    REG_DWORD, 5 to 200
SearchShowFolders
    Show the folder under each file
    REG_DWORD, 1 on, 0 off
SearchBestMatch
    Best match at the top
    REG_DWORD, 1 on, 0 off
    The one result whose name fits what was typed best, whatever its kind, comes first.
SearchWebUseAddress
    Search the web with a fixed address
    REG_DWORD, 1 on, 0 off
    Enabled, web searches open the web search address. Disabled or not set, they go to the default browser and the search engine set up there.
SearchWebName
    Name of the web search
    REG_SZ
    Shown as: Search <name> for ..., when the web search address is used.
SearchWebAddress
    Web search address
    REG_SZ
    Used when SearchWebUseAddress is enabled, and when the default browser isn't one Startline knows how to ask. Must start with http:// or https:// and hold {} where the words go. Anything else is ignored.
SearchChangeWindowsSettings
    Change Windows settings from search
    REG_DWORD, 1 on, 0 off
    Disabled removes every Windows setting search can change.
SearchWindowsSettingsPages
    Shortcuts to Windows settings and tools
    REG_DWORD, 1 on, 0 off
    Disabled removes search's shortcuts to Windows settings pages and tools, and the Control Panel, printer and default program links.
SearchPowerActions
    Power actions in search
    REG_DWORD, 1 on, 0 off
    Lock, sleep, sign out, switch user, restart and shut down as search results. Restart and shut down ask to be pressed twice. Each can also be removed on its own under Commands people can use.
SearchCalculator
    Calculator in search
    REG_DWORD, 1 on, 0 off
    Sums with functions and constants, number bases, conversions between hundreds of units with their prefixes, dates such as today + 30 days and the time in other time zones, worked out on the PC. Enter copies the result. Off unless set.
SearchCurrencyRates
    Currencies in the calculator
    REG_DWORD, 1 on, 0 off
    Converts between 30 currencies at the European Central Bank's reference rates, read from ecb.europa.eu once a currency is asked for, at most twice a day, and kept for offline use. Disabled, currencies aren't converted and Startline never contacts the bank. Needs SearchCalculator. On unless set.
SearchPhoneNumbers
    Call phone numbers from search
    REG_DWORD, 1 on, 0 off
    A phone number typed into search can be called with the phone connected through Phone Link. Only where Phone Link is installed.
SearchClipboardHistory
    Clipboard history in search
    REG_DWORD, 1 on, 0 off
    Texts in Windows' clipboard history, found by their words, to paste again. Only while clipboard history is switched on in Windows. Off unless set.
SearchBookmarks
    Bookmarks in search
    REG_DWORD, 1 on, 0 off
    The person's own bookmarks, the ones from the Bookmarks policy, and, with BookmarksFromBrowsers, those of the browsers on the PC. Off unless set.
BookmarksFromBrowsers
    Bookmarks from the browsers
    REG_DWORD, 1 on, 0 off
    Bookmarks of every profile of Chrome, Edge, Brave, Vivaldi, Opera, Helium and other Chromium browsers, and of Firefox. They're only read, never changed, and open in the browser and profile they come from.
BookmarksLeftOut
    Browser profiles left out of bookmarks
    list: REG_DWORD 1, its items in a subkey of the same name
    One per line, as Browser/profile folder, such as Chrome/Profile 2, Edge/Default or Firefox/default-release. Their bookmarks aren't searched.
Bookmarks
    Bookmarks
    list: REG_DWORD 1, its items in a subkey of the same name; fixed, they're added to people's own
    One per line: Folder|Name|Target or Folder|Name|Target|Arguments. Target is a web address, a file, a folder or a program; Folder can be empty or hold folders inside folders as Work/Tools. Environment variables such as %USERPROFILE% work. As a fixed setting they're shown to everyone and can't be removed; as a default they're the bookmarks people start with.
SearchWindowsSettings  [fixed only]
    Windows settings search can change
    REG_DWORD values named Allow_<item>, 1 allowed, 0 removed. Items: Setting_Wifi, Setting_Bluetooth, Setting_DarkMode, Setting_AppsDark, Setting_SystemDark, Setting_KeepAwake, Setting_Mute, Setting_DoNotDisturb, Setting_MicMute, Setting_Transparency, Setting_AccentTaskbar, Setting_AccentTitleBars, Setting_AutoHideTaskbar, Setting_TaskbarAlign, Setting_TaskViewButton, Setting_ClockSeconds, Setting_FileExtensions, Setting_HiddenFiles, Setting_ItemCheckboxes, Setting_CompactExplorer, Setting_ClipboardHistory, Setting_GameMode, Setting_Animations, Setting_SnapWindows, Setting_DragContents, Setting_FontSmoothing, Setting_WindowShadows, Setting_HoverActivate, Setting_ScreenSaver, Setting_PointerPrecision, Setting_SwapMouseButtons, Setting_StickyKeys, Setting_Autostart, Setting_Volume, Setting_MicVolume, Setting_Brightness, Setting_MouseSpeed, Setting_ScrollLines, Setting_DoubleClick, Setting_KeyRepeatSpeed, Setting_KeyRepeatDelay, Setting_ScreenTimeout, Setting_SleepTimeout, Setting_PowerMode
    Unticked settings are removed from search.

SEARCH: SEARCH BOX
------------------
SearchRegex
    Treat searches as regular expressions
    REG_DWORD, 1 on, 0 off
    The whole search is one regular expression, matched against names whatever the case. The switch in the search box turns it on and off.
SearchShowRegexSwitch
    Regular expression switch in the search box
    REG_DWORD, 1 on, 0 off
    Disabled hides the switch, and searches are then never regular expressions unless SearchRegex is enabled.
SearchShowHelp
    Help button in the search box
    REG_DWORD, 1 on, 0 off
    The ? that shows what can be typed: words, "exact text", wildcards, -without, ext:, kind:, size:, modified: and regular expressions.
SearchFileTypeButtons
    File type buttons under search
    REG_DWORD, 1 on, 0 off
    The buttons that narrow results to one kind of file.
SearchShowTime
    Show how long a search took
    REG_DWORD, 1 on, 0 off
SearchShowHints
    Keyboard hints on the results
    REG_DWORD, 1 on, 0 off
    The tooltip on each result that says what Enter, Ctrl+Enter, Shift+Enter and Esc do.

GENERAL
-------
StartWithWindows
    Start with Windows
    REG_DWORD, 1 on, 0 off
    Keeps the Start menu working after a restart.
TakeOverStartKey
    Start key and button open this menu
    REG_DWORD, 1 on, 0 off
    Shift + Start still opens the Windows menu.
TakeOverSearchKey
    Start + S opens this menu too
    REG_DWORD, 1 on, 0 off
    Other Windows shortcuts keep working.
SkipWelcome
    Skip the welcome note
    REG_DWORD, 1 on, 0 off
    Enabled hides the note shown on the first run.

MICROSOFT 365
-------------
M365Account
    Microsoft 365 account
    REG_DWORD, 1 on, 0 off
    Lets people sign in with a work or school account, for their calendar and to find people and mail. Disabled, no one can sign in and Startline never contacts Microsoft. Off unless set.
M365Calendar
    Calendar
    REG_DWORD, 1 on, 0 off
    The person's calendar in the panel beside the menu (CalendarPanel) and in the menu's Today section, with Join, answers to invitations and new events. Asks for Calendars.ReadWrite. Off unless set.
M365People
    People in search
    REG_DWORD, 1 on, 0 off
    Colleagues in search, to chat with in Teams, call or mail. Asks for User.ReadBasic.All. Off unless set.
M365Mail
    Mail
    REG_DWORD, 1 on, 0 off
    The person's mail in search, by subject, and their newest unread mail in the menu's Unread mail section. Asks for Mail.ReadBasic. Off unless set.
M365ClientId
    App registration (client ID)
    REG_SZ
    The application (client) ID of the organization's own app registration, a public client with no secret, used instead of the one built into Startline. Must be a GUID; anything else is ignored. As a fixed setting people can't change it; as a default they can enter their own in Settings > Microsoft 365 > Advanced.
M365TenantId
    Tenant
    REG_SZ
    The tenant ID or domain, such as contoso.onmicrosoft.com. Only accounts of this tenant can sign in. Not set, any work or school account can. As a fixed setting people can't change it.

AI
--
AiAssistant
    Questions for an AI
    REG_DWORD, 1 on, 0 off
    A search that starts with the AI keyword is a question for the AI profile in use, sent only when the person presses Enter or clicks Ask, and answered in place of the results. Disabled, the feature is gone and Startline never contacts an AI provider. Off unless set.
AiKeyword
    AI keyword
    REG_SZ
    What a search starts with to be a question for the AI, such as ? or ai:.
AiAskRow
    Ask row under the results
    REG_DWORD, 1 on, 0 off
    Every search gets a row at the end of its results that asks the AI about it, when clicked. Nothing is sent before that. Off unless set.
AiProfiles
    AI profiles
    list: REG_DWORD 1, its items in a subkey of the same name; fixed, they're added to people's own
    One per line: Name|Provider|Model, then optionally |Address, |web and |entra. Provider is anthropic, openai, openrouter or compatible (any OpenAI-compatible endpoint, such as Ollama, LM Studio or Azure OpenAI, whose address it then needs, such as http://localhost:11434/v1). An empty Model takes the provider's quick one. web lets the provider search the web for real links. entra signs in to the organization's own https endpoint or gateway (Azure OpenAI, API Management or any that takes a Microsoft Entra token) with the person's Microsoft 365 account, for Azure AI services; entra:<scope> asks for another scope, such as entra:api://contoso-ai/.default. Without entra each person gives their own key. As a fixed setting they're shown to everyone and can't be removed; as a default they're the profiles people start with.
AiDefaultProfile
    AI profile in use
    REG_SZ
    The name of the profile questions go to. Not set or not found, the first one.
AiOwnProfiles  [fixed only]
    People's own AI profiles
    REG_DWORD, 1 on, 0 off
    Disabled, only the profiles of the AiProfiles policy can be used, and people can't add their own: the organization fixes the providers, addresses and models.
AiWebSearch  [fixed only]
    Web search by the AI
    REG_DWORD, 1 on, 0 off
    Disabled, no profile lets its provider search the web; answers only have links and pictures the model knows.
AiProviders  [fixed only]
    AI providers people can use
    REG_DWORD values named Allow_<item>, 1 allowed, 0 removed. Items: AiProvider_Anthropic, AiProvider_OpenAI, AiProvider_OpenRouter, AiProvider_Compatible
    Unticked providers can't be used, in any profile.

UPDATES
-------
AutomaticUpdates
    Install updates automatically
    REG_DWORD, 1 on, 0 off
    Startline installs new versions by itself, restarting while its menu is closed. On an install for the whole PC, the Startline Updater task installs them as SYSTEM within the hour. Disabled leaves updates to the person, or on an install for the whole PC, to the administrator.
CheckForUpdates  [fixed only]
    Look for updates
    REG_DWORD, 1 on, 0 off
    Disabled stops Startline looking for new versions at all, for organizations that deploy them their own way.

WHAT PEOPLE CAN DO
------------------
Commands  [fixed only]
    Commands people can use
    REG_DWORD values named Allow_<item>, 1 allowed, 0 removed. Items: Command_Lock, Command_Sleep, Command_SignOut, Command_SwitchUser, Command_Restart, Command_ShutDown, Command_EmptyRecycleBin, Command_Customize, Command_PinPage, Command_RealStart, Command_Quit, Command_SettingsFolder, Command_ResetSettings
    Unticked commands are removed everywhere they appear. Removing Customize Startline also closes off the settings window.
RightClickOptions  [fixed only]
    Right-click options
    REG_DWORD values named Allow_<item>, 1 allowed, 0 removed. Items: Menu_RunAsAdmin, Menu_OpenWith, Menu_OpenLocation, Menu_Copy, Menu_Uninstall, Menu_Recycle, Menu_Properties, Menu_ShellMenu
    Unticked options are removed. Their keyboard shortcuts stop working too.
