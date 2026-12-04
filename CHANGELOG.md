# Changelog

## 1.1.6 — "[Image #1]" opens with a click

- **A click on "[Image #1]" in Claude Code opens the picture.** 1.1.5 said "Click to open" but opened it only with Ctrl+click, as other links inside programs that take the mouse.
- **Links inside such programs (Claude Code, OpenCode, vim) say "Ctrl+click to open"** (⌘-click on a Mac): a plain click there is the program's.

## 1.1.5 — clicks in OpenCode and Claude Code, and pasted files

- **Buttons in OpenCode take clicks again on servers with an older tmux** (3.4 and before, as Ubuntu 24.04 has). SSHeesh told the program the pointer had moved between pressing the button and letting go; tmux before 3.5 then lost the letting go, so no button worked and a few clicks selected a word instead.
- **Selecting text by dragging inside Claude Code holds.** The same moves broke a drag into many short ones.
- **Paste or drop .txt and .md files into a server's terminal**, as pictures: they go to `~/.cache/ssheesh/files` there and their paths are pasted, so an agent reads them. PNG pictures can be dropped too. Up to 10 files at once, text files up to 5 MB and pictures up to 20 MB; like pasted pictures, they're removed after a week, and nothing else in that folder is touched. Other files, and any that can't go this way, still ask which folder to upload into.
- **Click "[Image #1]" in Claude Code** (or a pasted file's path) to see it beside the terminal, on its own, with a × to close it.
- **Files: select rows and a card in the corner downloads them** into your Downloads folder with one click.
- **"Show in folder" after a download opens the folder it's in, with the file selected.** On Windows it opened some other folder.

## 1.1.4 — scrolling in Claude Code, and faster when you scroll fast

- **Scrolling inside Claude Code, vim and other programs is as quick as before 1.1.0, and smooth.** 1.1.0 sent such programs one step per notch of the wheel and slid their whole screen, header and input box too; now they get every step, and draw it themselves. The terminal's own history still glides.
- **Scroll faster when you scroll fast.** Quick turns of the mouse wheel go further, up to four times; a single notch moves as far as ever. Settings → Terminal, on by default.
- A scroll that glides never shows rows from an older frame.

## 1.1.3 — a file you edit is never sent blank

- **Editing a server's file in your own editor never puts an empty file on the server.** An editor that saves by emptying the file and then writing it could be caught in between, and the empty copy went up for a moment before the real one (and stayed there if the connection dropped right then). Now SSHeesh waits for the text.

## 1.1.2 — Update now installs it

- **"Update now" downloads the new version and restarts into it**, as 0.10's Download did. With Settings → Updates on "Ask me", or after "Check now", the button used to open the release's page instead. Where SSHeesh can't replace itself (a Mac app still in Downloads, a folder you can't write), the line still says why and offers the page.

**On 1.1.1 or older, with "Ask me"? No need to download anything.** Its Download button opens this page; instead:

1. Open Settings (the gear at the bottom of the sidebar) → **Updates**.
2. Set **Install updates** to **Automatically**.
3. SSHeesh downloads 1.1.2 by itself in a moment. When the line at the top says **SSHeesh 1.1.2 is ready**, press **Restart to update**. Not there yet? Press **Check now**.

Your servers, tabs and settings stay. Set it back to "Ask me" afterwards if you like: from 1.1.2 on, its "Update now" installs by itself.

## 1.1.1 — tidier insides

- Nothing you'd notice: small cleanups in SSHeesh's code that its checks asked for, with no change to what it does.

## 1.1.0 — paste a picture, smooth scrolling, and Files like on Windows

- **Paste a picture into a server's terminal.** Copy a picture or take a screenshot and paste it: Ctrl+V on Windows, ⌘V on a Mac, Ctrl+Shift+V on Linux. SSHeesh puts it in a private folder on the server (`~/.cache/ssheesh/pictures`) and pastes its path, which Claude Code and other agents open as a picture. What the picture says about where it came from isn't sent, and pasted pictures older than a week are removed with the next one. A file copied in a file manager still has to be dragged in.
- **Scrolling a terminal is smooth, and as fast as you like.** The lines glide to their place instead of jumping, and on Windows a notch of the wheel no longer throws a server's history some 25 lines at once. Settings → Terminal → Scroll speed sets how far it goes. With animations off, or your system's Reduce Motion on, nothing glides.
- **Buttons in OpenCode and programs like it take every click.** A hand that trembled during a click made it a drag, and the program took it for selecting text. The pointer is an arrow over such programs now.
- **A sleeping tab asks too.** With Settings → Reconnect on "Ask me", going to a tab that let go of its unused connection waits for Reconnect or a key, as a dropped one does. Copying in a dropped terminal no longer reconnects it.
- **Draw a frame to select files.** In Files, drag from the empty space or past a name; Ctrl and Shift keep what was selected. Dragging a name, or selected rows, still drags the files.
- **More keys in Files.** Shift with the arrows, Home and End (with Shift too), F5, and Alt+Up for the folder above. After Del, Return now deletes and Esc cancels, as on Windows.
- **Tabs keep their width.** An agent that starts or stops, or a tab that's connecting, shows its sign in place of the tab's icon, so the tabs beside it no longer shift.
- **Themes color everything.** The blocks in Settings, the lines and the tab you're on take your theme's own color. They were nearly the same grey in every dark theme.
- **Settings stays open.** Closing a window opened over it (What's new, the tour, Add a server, the command bar…) no longer takes you to the main menu.
- **The sidebar scrolls** when your servers don't fit, and dialogs and menus stay inside a small window. Containers' names can be read in a narrow pane.
- **Safer by accident, too.** Del and the menus in Files leave what the filter hides. A click can't move a file after a drag that was cut short. Clicking a file beside a terminal makes Files the pane your keys go to. Pasting into a dropped terminal connects it again.
- **Installers for Mac and Linux, beside the portable copies.** On a Mac, `SSHeesh-<version>-macos-arm64.dmg`: open it and drag SSHeesh to Applications. On Linux, `ssheesh-<version>-linux-x64-setup` installs SSHeesh for you alone, with no administrator, into your applications menu and as the `ssheesh` command; `ssheesh --install` does the same for the portable copy, and `ssheesh --uninstall` takes it away while your settings stay.
- **Newer Tor, SQLite and signing libraries**, with fixes for known weaknesses in the ones before.
- **The loading sign is the logo, waiting: `~_~`.** The green cursor blinks and the three dots light in turn.

## 1.0.2 — Check now checks

- **Check now in Settings → Updates works.** It looks for a newer version at once and says what it found: you have the newest, a new one is ready at the top of the window, or why it couldn't look.
- **New versions show up sooner.** SSHeesh looks every hour instead of every four, so a window left open hears about an update the same day.

## 1.0.1 — every server comes along

- **All your servers from 0.10 are here.** The first time 1.0.1 starts, every server 0.10 had moves over by itself, nothing to pick: saved passwords, labels, icons and colours with them, and the servers from your SSH config that 0.10 showed. One you brought over by hand already isn't doubled.
- **Drag your servers into your own order.** Hold a server in the sidebar and drag it up or down; a line shows where it lands, and the order stays after a restart.
- **Another server in + opens beside it.** Point at a server in the + menu and its New terminal and Files slide out next to it.
- **A dropped connection waits for you.** Going back to a tab whose connection dropped no longer reconnects it by itself: it says what happened and reconnects when you press Reconnect or type in it, unless Settings say to always reconnect automatically.
- **Small loading signs are clean again.** In tabs and lists the logo keeps its face and only its three dots light in turn.

## 1.0.0 — rebuilt from the ground up

- **A new SSHeesh, drawn by itself.** The window no longer runs inside a web browser: it's one program, written in Rust, that draws every pixel itself. It starts faster, uses less memory, and typing in a terminal reaches the screen sooner.
- **Your servers come along when you say so.** 1.0 keeps a list of its own. The welcome, and Add a server, offer to bring over the servers you had in 0.10 and to pick from your SSH config; your settings and snippets come over by themselves the first time.
- **Find anything from one bar.** Servers, folders, commands, snippets and settings. A command for a server is never picked for you: you move to it and press Return.
- **Files can open in your own editor.** Pick a file and choose the editor; every save goes back to the server, and a change made there in the meantime is shown before anything is overwritten.
- **Drag a tab out of the window to give it a window of its own.** Let go well past the window's edge and the tab opens in a new window under the pointer, with a card following the pointer on the way. It's the same tab: a terminal keeps its session, what it printed and the program running in it; Files keeps its folder and the file you're editing. A tab's right-click menu has "Move to new window" too.
- **The security check, recipes and snippets are here.** A fix shows exactly what will run and runs only after you say yes, twice on a server labelled Production.

## 0.10.14 — files land where you drop them

- **On Windows, files dragged out land in the folder you drop them on.** Let go over the desktop or an Explorer window and they download there; the question names the folder first. Anywhere else, and on macOS and Linux, they still go to Downloads. Nothing already there is replaced.
- **A card flies with the files you drag.** A folder or a file, a count when there are several, and what letting go will do. Past the window's edge the window says so and the pointer turns into a folder with an arrow.

## 0.10.13 — drag files into a folder, or out to download

- **Drag files onto a folder to move them.** Select files in Files and drag them onto a folder in the same list, onto “..” for the folder above, or onto the same server's other Files tab. Nothing there is replaced: a name that's taken stays put and SSHeesh says so, and Undo in the note moves everything back.
- **Drag files out of the window to download them.** Let go past the window's edge and SSHeesh asks whether to download; they land in your Downloads folder.

## 0.10.12 — Docker cleanups that clean

- **Docker cleanups do their job.** Unused images, build cache and stopped containers in the disk window asked Docker's "[y/N]" with nobody there to answer, so nothing was removed, or a terminal waited for you to type y. They now go ahead once you press Run.

## 0.10.11 — unpack archives, other servers from +, and your XPipe servers

- **Unpack archives in Files.** Right-click a .zip, .tar.gz or other archive and pick Unpack. What's inside lands in a folder named after it, or as itself when it's a single folder, and nothing already there is replaced. Works with .zip, .tar (gz, bz2, xz, zst), .7z, .rar and single .gz files; if the server has nothing that opens one, SSHeesh says what to install.
- **Open a tab on another server from +.** Below a terminal and Files for the server you're on, the + menu lists your other servers: pick one for a terminal or Files there.
- **Bring your servers over from XPipe.** In Add a server, Import from XPipe lists the servers XPipe has on this computer; tick the ones you want. Passwords stay in XPipe, so a server that needs one asks the first time. Servers reached through a jump host can't come along yet.

## 0.10.10 — Files that let your computer rest

- **Files doesn't keep the window busy.** A new Files tab kept its loading line and refresh icon going after the folder had shown, and while that tab was on screen the window redrew without a pause: on a test machine SSHeesh used four to six times the processor it needs. Over a day that can make a laptop warm and everything slower, until a restart. The line now stops as soon as the folder is there.

## 0.10.9 — Win+V, and shortcuts on every keyboard layout

- **Win+V pastes into terminals.** Windows' clipboard history pastes by pressing Ctrl+V for you, with a key that has no place on the keyboard. The terminal took that for a plain Ctrl+V and sent it to the server, where programs answered in their own way: OMP with "Clipboard here belongs to the SSH host". It counts as a paste now, on any layout.
- **Shortcuts follow the letters on your keyboard.** On German, French and other layouts with Latin letters, a shortcut's letter was wherever a US keyboard has it: on a French keyboard, the key marked Z closed a tab. Now it's the key marked with that letter. Layouts without Latin letters, such as Russian, still go by the key's place. A shortcut you set yourself on such a keyboard may need setting again.
- **Saving and pasting in Files on a Russian layout.** Ctrl+S (⌘S on a Mac) did nothing there, and Ctrl+V only worked through a fallback, if it worked. Both work now.
- **Ctrl keys in terminals on Linux on a Russian layout.** Ctrl+C, Ctrl+L, Alt+B and the like sent nothing, and Ctrl+Shift+V didn't paste. They work now.

## 0.10.8 — photos and videos in Files, and a Mac app that needs no Homebrew

- **Photos and videos open in Files.** Open one and it's in the preview, on a server or on this computer. Pictures show at once, and a video plays and jumps to any place without the whole file coming first, through Tor too. With a photo open, the arrow keys go through the rest of the folder. An SVG keeps its Source tab, to edit it. What this computer can't decode says so and offers the download. With Tor on, a video made to send a player to the internet, around Tor, isn't played.
- **The Mac app starts on any Mac.** Since 0.10.0 the Apple Silicon app needed a library from Homebrew, which was there because the machine that builds it has it, and without it the app couldn't start. It's inside the app now, and a release no longer goes out if the Mac app needs anything a Mac doesn't have.
- **No more "61;6;7;21;22;23;24;28;32;42c0;10;1c" at the prompt on Windows.** Windows' console answers tmux's question about the terminal a character at a time, and through Tor or on a bad connection that took longer than tmux waits for. For the first seconds after connecting, when these answers come, it now waits longer; after that Esc is quick again. Mouse clicks get more time through Tor too.

## 0.10.7 — the window doesn't freeze on Windows

- **The window no longer freezes on Windows.** Since 0.10.4 it could start passing the keyboard back and forth inside itself, hundreds of times a second: the terminal blinked, keys went nowhere and some clicks did nothing, with Tor on or off. A change made for Alt+Tab caused it, and it's gone. If a terminal ever stops taking keys after Alt+Tab, tell us.
- **Real Windows checks this from now on.** Changes to the window and the terminal now run the app on a real Windows computer, with a real mouse and keyboard, before they can ship.

## 0.10.6 — typing can't switch Tor off

- **Typing can't press the Tor button.** After a click on the onion the keyboard stayed on it, so the terminal took no keys, and every space or Enter you typed switched Tor off or on, moving your terminals each time. While it was off they connected from your own address. A click in the sidebar, the top bar or a pane's header now leaves the keyboard where it was.
- **Dialogs keep your keys away from the server behind them.** Settings opened with its gear now takes the keyboard, and Tab stays inside. When a dialog closes, the keys go to the pane you're on, never to a terminal you've moved away from, where a password could end up in the wrong server's history. Files and Stats take them from a terminal beside them when you move there.
- **The first "/" in Files' path goes to the top of the disk.** A click on it used to open the field for typing a path.
- **The window doesn't wait while a terminal's connection closes.**

## 0.10.5 — type right after Reconnect, and Files that keep up with your keys

- **Typing works right after Reconnect.** The button you pressed took the keyboard with it when it went away, so a terminal that was back took no keys until you clicked it, and looked as if it hadn't reconnected at all. This goes for Reconnect, Now and Try again. The keyboard now stays with the terminal.
- **A password when a terminal comes back from idle.** A terminal that had let go of its unused connection threw away every key until it was connected again, so if ssh asked for a password or a passphrase, there was no way to answer. Your keys now reach it. Keys typed before it asks still go nowhere, so a password typed ahead doesn't show on screen.
- **You can see it trying.** "Reconnecting…" shows when coming back takes more than a moment.
- **".." works every time.** Double-clicking it went up one folder and then did nothing until you moved the pointer, because clicks in one spot keep counting. Every double-click now counts, on folders and files too.
- **Ctrl+A in Files, wherever the keyboard is.** It worked only on an English layout, with the file list holding the keyboard. It now also works on other layouts, with Caps Lock, right after a menu closes, and when Files has just opened. In a terminal beside Files it's still the start of the line, and in a text field it selects the text. Ctrl+F in Files works on other layouts too.
- **Right-click menus that don't overlap.** Opened near the window's edge, a long item wrapped over the ones around it. Menus now keep their width and move away from the edge. No item looks chosen until you choose one, Enter on a menu just opened no longer runs its first item, and arrows and Delete keep working after a menu closes.

## 0.10.4 — a terminal that keeps up through Tor

- **Typing through Tor takes half as long.** ssh sends keys on a steady beat, with fake ones between, to hide your typing rhythm, and through Tor that nearly doubled what a key takes: 118 to 150 ms with it, 60 to 81 ms without, in our tests from a datacenter. Your own connection adds its share. So through Tor it's off now. That means your provider, Tor's relays and the server's network can see when you press keys, which can show how long a typed password is and hint at what you typed, though they can't read it. Settings → Privacy → Hide my typing rhythm keeps the protection, at about twice the delay per key.
- **No more getting stuck on a bad route.** One timing says almost nothing about a Tor route, so about one pick in four landed on a slow one and stayed there for 25 minutes. SSHeesh now times six routes three times each instead of twelve once: in our tests none of 30 picks was slower than 400 ms, where 7 of 30 were, and the worst went from 4.3 seconds to 0.3. A first connection takes about half a second longer. Fewer routes also means less chance of a hostile relay ending up on yours. One slow connection no longer throws a good route away.
- **Typing during a transfer.** On macOS and Linux a key could take over a second while a file moved through Tor, waiting behind it on the same connection. A transfer now gets a connection of its own, and a key takes about 125 ms meanwhile.
- **Folders through Tor travel compressed.** Folders of text arrive over 4 times faster, both ways, with zstd or gzip on the server. Photos and videos go as they are.
- **A download on a weak route moves.** If a download through Tor starts out slow, it moves to another route, twice at most. Slow downloads went from 41% to 15% in our tests, and the route that worked stays for that server's next ones.
- **The keyboard stays with the terminal after Alt+Tab.** On Windows the terminal could stop taking keys until you clicked it. Two things could cause that, and both are handled.
- **See how much typing could appear instantly.** Settings → Terminal can count it, off by default, so we can tell if showing keys before the server answers is worth building. It draws nothing, sends nothing and keeps no text, only totals.

## 0.10.3 — Tor starts on Windows

- **Tor starts on Windows.** Since 0.10.0 it stopped at 15% on every Windows computer, whatever the network or the clock, with one processor core running flat out. A library Tor relies on finds the furthest date a computer's clock can hold by trying ever smaller steps, down to a billionth of a second. Windows' clock counts in steps of a hundred of those, so the smallest ones changed nothing and the search never ended. SSHeesh now carries a corrected copy, and Tor is on within seconds.
- **Tor says when it's stuck.** "Tor is on" now comes when it is, not when you click. If it isn't connected after 25 seconds, a note says so and why, and the onion gets a red dot. With no progress for 90 seconds it starts over by itself, so a very slow network still gets there, and files left unreadable by a crash or a full disk no longer stop it for good.
- **A log, and a way to start over.** Settings → Privacy has Show log and Start fresh. The log holds what Tor does, with no addresses or server names in it, so it can be sent to someone. On Windows, Tor's files can stay in use while SSHeesh runs; Start fresh then says so, and finishes the next time you open SSHeesh.
- **Tor is now tested on real computers.** Each change to it starts Tor on Windows, macOS and Linux, from a folder with spaces in its name, and connects to a server through it, on Windows with both its own ssh and Git's. The test fails if the connection reached the server any other way than through Tor.

## 0.10.2 — find in the terminal, and a safer paste

- **Find in the terminal.** Ctrl+F (⌘F on a Mac) opens a find bar, as in a browser: matches marked, a count, Enter for the next older one and Shift+Enter for the newer. It looks through everything, not only what's on screen, also the history tmux keeps on the server, and finds what a long line wraps in two. vim, less and other programs that read Ctrl+F keep it, and in Files it's still the filter. The key can be changed in Settings → Keyboard.
- **Pasting files asks first.** Ctrl+V in Files uploaded what was on the clipboard at once, and that could be something copied long ago, or by another program. It now says what's going and where, in full; what looks private (`.ssh`, `.env`, keys) says so, and Enter there means no. On a Mac, text a server put on the clipboard can no longer pass for a copied file.
- **Tor's clock moves less.** The correction from 0.10.1 relies on what Tor's relays say, and enough lying ones could misuse it. It now only makes up for a clock that's behind, by up to 30 days, and only when Tor is stuck. A clock further behind, or ahead, gets a message to set it right.
- **Smaller fixes from a security check.** The terminal's picture holding can't be thrown off by other ways of writing its mark, and a server can't fill this computer's memory through the answer to one command.

## 0.10.1 — Tor with a wrong clock, files you can paste, a terminal that holds still

- **Tor starts when your computer's clock is off.** With a clock days behind, Tor stopped at 15% for good, and days ahead at 7%, and nothing said why. Tor's relays tell it the time, and once they agree SSHeesh runs Tor by that clock; your computer's clock stays as it is. Tor then starts on its own, which can take up to a minute. A clock more than 7 days ahead still has to be set right, since Tor would otherwise have to accept an old list of relays. While Tor starts, its button and Settings say what holds it up: the clock, no internet, or a network that blocks Tor.
- **A terminal that doesn't flicker.** An agent with a lot of output (OMP, say) erases the screen and prints it all again, and over a network that arrives in pieces, so you saw empty and half-drawn screens. A burst of output now shows as one picture. What you type still answers at once.
- **Paste files into Files.** Copy files on your computer, press Ctrl+V (⌘V on a Mac) in Files, and they upload to the folder you're looking at. It's in Files' menus too.
- **See what's in a folder without going there.** The » beside a folder lists what's inside right there; a file opens in the preview while you stay where you are. The right arrow key opens the list too.

## 0.10.0 — Tor, in one click

- **Connect through Tor.** The onion above Settings sends everything to your servers through Tor: terminals, files, stats and tunnels. Servers and their logs see a Tor address instead of yours, and your internet provider sees Tor, not which servers you use. Tor is built in, with nothing to install. If Tor can't carry a connection, the connection isn't made: nothing goes around it, not even a name lookup. Turning it on moves terminals in `tmux` over without losing their place. Servers on your own network connect directly; one reached through a jump host or a ProxyCommand of your own in `~/.ssh/config` doesn't connect while Tor is on, since Tor would quietly replace that route.
- **Fast, for Tor.** Before a server's first connection SSHeesh times a dozen Tor routes to it and keeps the quickest. In our tests a keystroke came back in about 70 ms, against about 115 ms on a random route. If one turns slow, right-click the onion for new routes.
- **An onion beside the server's name** while Tor is on: green when the terminal goes through Tor, amber when it doesn't yet.
- **No sidebar button in compact mode.** It did nothing there, since the sidebar slides in at the window's edge.

## 0.9.2 — compact mode that hides again, and links that paste

- **Compact mode's sidebar and top bar go away again.** A quick flick to the window's edge and back could leave one out for good, since it appeared after the pointer had already passed; a drag or leaving the window could too. Now it goes as soon as the pointer is elsewhere, or SSHeesh loses focus. A menu opened from it still keeps it out.
- **A link copied as a link pastes.** Copy Link in Safari or Telegram puts no plain text on the clipboard, so pasting it into a server's terminal pasted nothing, and Claude Code there said the clipboard belonged to the server. The link goes in now, and rich text pastes as its words. A picture can't be pasted into a server's terminal; SSHeesh says to drag its file there instead.

## 0.9.1 — Enter after a new folder, and secrets you can see are hidden

- **Enter opens a folder right after you make or rename it.** The new folder was picked, but Enter and the arrows did nothing until you clicked it, because the keyboard stayed with the name field that had gone.
- **Hidden secrets look hidden.** A covered token or password was a row of dots in the text's own color and easy to read past; it's now a pill in the accent color with a lock in front, brighter under the pointer. A click still shows it.

## 0.9.0 — terminals that rest, uploads without a trace

- **Unused terminals let go of their connection.** A terminal on a server with `tmux` that you haven't typed in, and that printed nothing, for 20 minutes disconnects, so nobody holds a connection nobody uses; its shell keeps running on the server. Press any key or Reconnect and it's back, with what happened meanwhile. The key that wakes it isn't typed, and nothing you type reaches the server before it's connected again, so a password typed too early never shows. Pick 15, 20 or 30 minutes, an hour or never in Settings → Terminal. Terminals without tmux, where disconnecting would end the shell, stay connected.
- **Uploads leave their metadata behind.** Photos lose where and with what they were taken, PDFs and Office files lose author, company and the app that made them; a cleaned copy goes to the server, your file stays as it is. The upload card says what came out. Folders arrive dated by the upload, without Mac extras. Turn it off in Settings → Privacy.
- **Streamer mode never shows a password.** A secret you'd clicked to see stayed visible after you turned streamer mode on, and a password in an address like `postgres://user:password@host` showed once streamer mode had hidden part of it (on a server whose user is called "postgres"). Both stay dots now.
- **A README that shows what's different**, with new animations: a dropped connection that tells you what you missed, secrets and streamer mode, the security check-up with a fix, clicking a path in an agent's output, and seven ways to lay out the window.

## 0.8.2 — smoother terminals, and no grey under the welcome

- **Smoother wheel scrolling and fast output.** Since 0.8.1 a screen drawn in a few pieces (scrolling a server's terminal with the wheel, a program redrawing, a lot of output at once) could show half drawn for a moment, or wait a beat. It now reaches the window whole, as soon as it's done.
- **No grey under the welcome.** With links and addresses highlighted, what came after a link, and the rest of the screen below it, could take on the grey of the welcome's logo.
- **Updating installs the newest version.** An update found a while ago is looked up again as it installs, so one that came out since isn't skipped.

## 0.8.1 — quicker, and easier on your servers

- **A busy terminal doesn't slow the window down.** A `cat` of a big file or a long build log sent the window one message per read, tens of thousands a second. While output keeps coming it now arrives in small batches; after a pause it still comes at once, so typing feels the same.
- **The window doesn't wait on the keychain or the disk.** Adding, removing and listing servers, forgetting a password, trusting a server's key and Snap Layouts happen out of its way.
- **Server stats ask the server far less.** The look every two seconds at CPU, memory and network started ten programs on the server; now it starts none, and disks, the month's traffic and the server's name are read every 30 seconds. Stats stop asking a computer that can't give them (This computer on a Mac), ask less often while they fail, and wait while the server's terminals reconnect. The container list asks less while it fails, and not while the window is hidden.
- **Tunnels sit still.** Each one woke ten times a second to check on its ssh; now it waits for ssh to finish.
- **Files scrolls smoothly.** A long folder no longer draws the whole list again on every frame of a scroll, and its dates take far less work to write.
- **Terminals do less each time they draw.** Hidden secrets are looked for only in lines that changed, highlighting does less work per piece of output, and a terminal in another tab marks its links when you come back to it.
- A progress bar that reports the same value again no longer redraws the window.

## 0.8.0 — a calm new look, and a safer server in a click

- **Security check-up and Free up disk space (once "What's using the disk"), at the foot of the sidebar.** Two buttons over Settings look at the server you have open; with several open, you pick one. They've left the tab and stats menus, where they were one more thing to read past.
- **Run, instead of Paste into terminal.** A check-up fix or a cleanup runs on the server when you press Run, without a terminal, after one question, and says how it went (its output, or the error); the check comes back up to date. One that needs you (sudo asks for your password, or a package manager asks whether to go ahead) opens in a new terminal instead, with what to type in plain words. A recipe's steps run in the server's terminal, so what they print is there to compare.
- **SSHeesh Default, the new look:** a warm, quiet dark with a soft green accent and status colors to match. Midnight is still in Settings → Appearance. If you kept the look SSHeesh came with (Midnight in blue), you're moved over once; a theme or accent you picked stays. A warm orange, Terracotta, is in the accents too.
- **Win+V pastes into terminals.** Windows' clipboard history (and the emoji panel) typed nothing, because the terminal thought the Win key was still held down.
- **Icons from one set.** Search, the two new buttons, Settings and Add server are drawn like the server icons beside them: in lines, or with the pixel icons, in pixels, the logo too (as the terminal's welcome draws it).
- **The green is softer**, in the logo, the welcome, status colors and the app icon.
- **Quieter terminals.** The buttons that start an agent show up when you point at the pane's title, instead of sitting over every terminal in four colors.
- **Pasting can't run things by itself.** A paste loses the control characters a terminal would take as keys (Esc, Ctrl+U, a lone Enter), so text can't end the shell's paste guard early and run a line.

### Fixed
- **Grey blocks in Mac terminals stay away.** When macOS took the GPU back (after sleep, or with many terminals open), a terminal went on drawing without it for good, and WebKit's grey blocks came back. Now the GPU comes back, and a terminal out of sight for half a minute gives its GPU back so the ones on screen keep theirs.
- **No more rainbow over agents and full-screen programs.** Error, warning and address highlighting stays out of the way while Claude Code, Codex, OpenCode, oh-my-pi, vim, htop or less runs: they redraw lines in pieces, and the highlight landed on half an address one time and not the next.
- **No stray dotted lines.** A path's dotted underline goes as soon as its line is drawn again, instead of staying where the text was while an agent's spinner keeps output coming.
- "Open new terminal here" and starting an agent work in Windows' PowerShell, which has no `&&`.
- **Dialogs keep the keyboard.** Shortcuts no longer open tabs behind a dialog, and Tab and Esc stay in it, instead of typing into the terminal behind.
- **Menus work from the keyboard:** arrows move through them, and Esc closes the menu without clearing the files you picked.
- Esc in an icon or color picker closes just the picker, not Add server (with what you typed) or Settings.
- The tab you're on stays in sight in a long row of tabs, which fades where more are off to the side.
- A recipe stepped aside sits in the top bar beside the tabs, instead of over them.
- Add server brings the connection test's answer into view.
- Settings' close button no longer covers what's under it as you scroll.
- Archive is in the menu of several picked files too.
- Filtering a long folder starts at the top of what it found, at once.
- Keeping an edited file open after "Discard your changes?" leaves the list on that file, and the question names it.
- The server card names the disk it means ("Disk /mnt/backups"), and doesn't say "no terminal" for one that just hasn't connected yet.
- Dialogs fit a short window, with their buttons in sight.
- Text on the accent color stays readable whatever the accent.

### Security
Severity is rated with how likely an attack is; in brackets, what it would be on impact alone.

- **A server file name could place a download outside Downloads on Windows.** A Linux file named like `x\..\..\AppData\…\Startup\evil.bat` landed in the Startup folder and ran at the next sign-in. Names are now made into one plain Windows name. Severity: Low (High without likelihood).
- **A folder name could run a command when you opened a terminal in it.** "Open terminal here", "Open in main terminal", starting an agent and dropping a file on this computer's terminal typed the name with only quotes around it; Ctrl+U and Enter inside a name acted as keys. Such names are now refused with a note, and the quoting also holds in fish and PowerShell. Severity: Low (High without likelihood).
- **Server output could set your clipboard to a command that ran when pasted.** Programs may copy (OSC 52); what they copy and every paste now lose those keys. Severity: Medium (High without likelihood).
- **Copying between servers with Replace took everything the first server sent.** A compromised server could add, say, `.ssh/authorized_keys` next to the folder you copied. Only what you picked arrives now. Severity: Low (High without likelihood).
- **A saved password could be given to a jump host.** Behind ProxyJump, the hop's own login got it. It's now typed only for the server it's saved for, and not at all behind a hop with an ssh older than OpenSSH 8.4, which can't show who's asking. Severity: Low (Medium without likelihood).
- **A container's label could make up a container whose name was a command,** typed by the "pick a container" snippets. Names docker and podman can't give are dropped. Severity: Low (High without likelihood).
- **The Windows app could start an `ssh.exe` or `tar.exe` from its own folder,** which for the portable app is often Downloads. It now looks only where Windows keeps programs. Severity: Low (High without likelihood).
- **On Linux without a Downloads folder, downloads went straight into your home folder,** where a server's `.bashrc` would be live. They go to ~/Downloads now. Severity: Low (High without likelihood).
- **A server's key was fetched through a file in the shared /tmp** (Linux), where another user on the computer could slip in a key of their own. It's fetched in your own ~/.sshee now, only lines for that server are kept, and nothing is offered to trust without a fingerprint to compare. Severity: Low (Medium without likelihood).
- **An upload into a folder others can write to (/tmp) could go into a file someone else made** under its temporary name. Its temporary file is always new now. Severity: Low (Medium without likelihood).
- An archive whose name has a `:` in it is no longer taken by GNU tar as a file on another computer. Severity: Low (Low without likelihood).

## 0.7.3 — the Windows app updates more surely

- **The Windows app (SSHeesh.exe) updates itself more surely.** It gives your antivirus a moment to look at the new version before swapping it in, and tries again while something else holds the file. If Windows Security takes the new version away (SSHeesh isn't signed yet), it says so and where to allow it, instead of "the file can't be found". If the running copy can't be replaced, the new one is left next to it as `SSHeesh-<version>.exe`, to open by hand. Each failure now says which step it was. The update to this version still runs the old way, so if it fails, download it from the release page once.

## 0.7.2 — at the right line

- **A path with lines opens at them.** Click `notes.md:242-296` (or `main.rs:12`, `main.rs:12:5`, GitHub's `#L10-L20`) and the file opens beside the terminal scrolled to those lines, with a band marking them and "lines 242–296" over the file. Formatted Markdown marks the paragraphs, headings and code those lines make up; Source marks the lines themselves. Before, the line number was dropped and the file opened at the top.
- **Old temporary files can always be cleaned up** from "What's using the disk": the Temporary files card shows whenever anything in /tmp or /var/tmp is over a day old, with how much it frees, instead of only from 50 MB up. It starts at files a week old when there are any, else a day.

## 0.7.1 — a click opens it

- **A click on a path or link in the terminal opens it**, no Ctrl or ⌘ needed: the file beside the terminal, a link in your browser. A double-click or a drag across a path still just selects it, and Ctrl+click (⌘-click) still opens at once.
- **This computer in the Pixels style** is a small old desktop, so it's plainly pixels like the rest; the laptop it was looked just like the line one. The laptop is still in the icon picker, now with pixel corners.

## 0.7.0 — files that don't fall over, secrets that stay hidden

- **Uploads and downloads go on after a dropped connection.** When the Wi-Fi drops or the laptop sleeps, the card in the corner says it's waiting, and once the server answers again it carries on by itself: a file from the very byte it stopped at, a folder (and a copy between two servers) from the start. It waits up to ten minutes without getting anywhere, and Stop works all the while. A file that changed on the server meanwhile is fetched again from the start, so nothing comes out mixed.
- **Secrets in the terminal show as dots.** GitHub, GitLab, OpenAI, Anthropic, Stripe, Slack, AWS, Google and Telegram bot tokens, JWTs, private keys, and whatever follows `PASSWORD=`, `api_key:` and the like, or sits as a password in a link. The name stays readable, ordinary words like `max_tokens: 4096` stay as they are, and the dots are there from the first moment the text is, never a flash later. Click one to see it; in streamer mode they stay hidden, clicked or not. The "While you were away" card hides them too. Settings → Terminal → Hide secrets.
- **Two styles for server icons: Lines and Pixels.** Clean bold lines, or pixels like the >_< logo, for all your servers at once: switch in the icon picker (right-click a server → Icon and color) or in Settings → Layout → Server icons. There are 30 icons now, among them AI, Git, mail, monitoring, backups, VPN, chat, a shop and smart home, and any color of your own beside the six ready ones. This computer is drawn in the same style.
- **Bigger icons in the slim sidebar** when it shows no load, a little smaller when it does. The load beside the icons is now off for everybody; Settings → Layout → Server load brings it back.
- **Compact mode hides what you pick:** the sidebar, the tab bar, or both (both also hides the vitals, as before). The shortcut brings back the one you used last, and the tab bar slides in over your work, not over the sidebar.
- **A calmer top bar.** The Files, Tools and side-by-side buttons are gone from it: Files and a server's tools are in the menu under its name and on right-click, side by side is Ctrl+Shift+S or dragging a tab onto the page. Settings is a bigger gear at the bottom of the sidebar, and in the top bar only while the sidebar is hidden.

### Fixed
- "Main menu" in the top bar stays on one line beside many tabs.

## 0.6.8 — every server's tabs, side by side

- **One row of tabs for every server.** The tabs along the top are all your servers' tabs, as in a browser, and each says whose it is once more than one server has tabs open: “Files (web-1)”, “Terminal 2 (Claude Code, web-1)”. A thin line stands between one server's tabs and the next. Clicking a tab goes to its server, Ctrl+Tab goes through all of them, you can drag any of them anywhere, and the row stays on the main menu. Closing a server's last tab goes to the tab beside it instead of the main menu.
- **Two servers side by side.** Drag a tab of another server onto the page and it shows beside the one you're on: its Files beside this one's, its terminal beside this one's. Each half says whose it is, and the toolbar follows the half you're in. As with any pair, another tab shows on its own and either of the pair brings both back; × sends it back to its own server, still open.
- **Copy files from one server to another.** Drag files from one server's Files onto another's beside it, into the folder open there or onto a folder, or right-click them and pick the server and the folder (Copy to another server…). Folders too. They go straight through SSHeesh, so the servers don't need to reach each other and nothing waits on your disk; progress and Stop are on a card in the corner, nothing is replaced without asking, and a stopped copy leaves nothing behind. From This computer's files it's an upload.
- **A download's note opens its folder** with the file picked out: click “Downloaded …”.

### Fixed
- **No more grey blocks and smeared colors in Mac terminals.** Macs now draw terminals with the GPU, as Windows does; the other way left stray color blocks behind in the Mac's WebKit. It's switched on once for Macs that had it off by default (Settings → Terminal → Draw with the GPU).
- The server's name at the top left keeps its room when there are many tabs.

## 0.6.7 — the welcome, with any hosting

- **SSHeesh's welcome shows even when your hosting adds a script of its own** to the server's message. A script that adds nothing to what you see no longer makes the server look like it has a welcome of its own; one that does still counts. Backup copies of scripts (`.dpkg-old` and the like) are left out, as the server leaves them out too, and the standard scripts of Azure, minimal Ubuntu and Debian are known.
- **A firmware update waiting** (fwupd) is kept with the other notices, instead of making the server look like it has a welcome of its own. Notices about an old release, the hardware support stack, a disk check at the next reboot and updates that couldn't install on their own stay too.

## 0.6.6 — the welcome on Ubuntu

- **SSHeesh's welcome shows on Ubuntu servers too.** Ubuntu's own message (its news, help links and system summary) is the distribution's, not the server's, so SSHeesh's welcome takes its place; before, Ubuntu's news made it look like the server had a welcome of its own. A server has its own when there's text in /etc/motd or a script someone added to /etc/update-motd.d. The notices stay, in their paragraphs: updates, a security update, a new release, ESM.

## 0.6.5 — tabs on top, a welcome, your own colors

- **A welcome for your servers.** A new terminal shows the server's own welcome if it has one, and SSHeesh's if it doesn't: the logo beside the system, uptime, load, memory and disk, containers and updates waiting. The server's notices (updates, a restart needed) always stay. Settings → Terminal → Welcome: SSHeesh's every time, only the first time, the server's own, or nothing; pick what it shows and add a line of your own, with a live preview.
- **Tabs are along the top by default**, as in a browser, and only there: they no longer show under the server at the same time. Under each server is still a choice in Settings → Layout. The server list says "Needs you" when an agent on that server waits for an answer.
- **The server list is a slim column of icons by default**, so your work gets the room; point at an icon for the server's name, and it stays quiet: no load meters unless you turn them on (Settings → Layout → Server load). Settings → Layout → Server list → Names brings the wider list back.
- **× never closes a tab while panes are side by side**, in either layout: it takes the pane off the screen and the tab stays, to close from the tab list. A pane on its own closes with × as before.
- **Your own colors.** Pick any accent color from a palette, and give the terminal your own background and text color ("Your own" under Settings → Terminal).
- **The interface size slider no longer jumps**: the new size applies when you let go.
- **Clearer settings**: groups like Highlighting have a heading of their own instead of looking like one more setting.
- The tour draws tabs where yours are.
- **Faster connects** where the system tries Kerberos first (Debian and Ubuntu do): SSHeesh skips it.

### Fixed
- **Paths are underlined in tmux sessions too**, where agents usually run; before, only plain shells got the marks.
- **Ctrl+click on a file** opens the file beside the terminal every time; when the two were being put side by side, it sometimes showed only its folder.
- **Ctrl+click on a path that's gone** (a log that was just deleted, say) says so clearly, and a search that takes a moment says it's looking.
- **Ctrl+click finds** paths with brackets in them (`app/[id]/page.tsx`), and gives up after a few seconds instead of searching a big home folder for long.
- **Side by side, one tab at a time:** closing one of three panes keeps the other two; switching the layout in Settings keeps the tab you're on visible; dropping a tab on the middle of a pane swaps it into the pair; Split adds a pane; Ctrl+Tab goes through all tabs.
- **Your own terminal colors** apply to open terminals right away.
- **Dialogs opened from Settings** (What's new, choosing ~/.ssh/config servers) show on top instead of behind it, and Esc closes only the dialog on top.
- **Streamer mode** also hides names and addresses in the ~/.ssh/config list, the command bar's folders, notifications, tooltips and container errors.
- **Two servers with the same name** no longer mix up in the command bar.
- **The welcome for returning users** no longer adds every server from ~/.ssh/config, and "Show the welcome again" shows the whole welcome.
- **Ctrl+Shift+Z is redo** in text fields again.
- **Adding a server typed as `1.2.3.4:2222`** keeps the port, and port 0 is refused.
- **The portable app** no longer opens the download page by itself every few hours when an automatic update fails.
- **Pasting a lot of text** into a terminal whose program isn't reading can no longer freeze SSHeesh.
- **1Password's SSH agent** works on a Mac (its path has a space).
- **A dropped connection** is never mistaken for a refused login because the server's last output said "Permission denied".
- **Closing a tab you hadn't opened since launch** ends its session on the server too.
- **Agent buttons** open a new terminal when SSHeesh can't tell whether a program is running, instead of typing into it.
- **"Needs you"** no longer fires for prompts that report their folder (oh-my-posh, Windows Terminal setups).
- **Linux: no crash** when a saved password is read from the keychain, which could break the server list until a restart.
- **Tunnels** start once, from the main window, and a removed server's tunnels stop.
- **"Paste into terminal"** never goes into a container's shell or logs.
- **Security check-up:** private addresses (10.x, 192.168.x, Docker, Tailscale) aren't called open to the internet, and it doesn't offer to turn off password login while SSHeesh itself logs in with a password.
- **Network traffic** is no longer counted several times over bridges, bonds, VLANs and Proxmox devices.
- **Snippets** leave Go templates like `{{end}}` alone, and Paste puts a multi-line snippet in as one paste instead of running each line.
- **Files:** a link to a folder downloads as the folder, not just the link. Uploading several files asks once about every file that would be replaced, and replacing keeps the old file's permissions. Unsaved edits ask before a folder change or another file closes them. Files that aren't UTF-8 open read-only instead of being saved back changed, Windows line endings stay as they were, and a dropped connection can't leave a file cut off. A folder that fails to open says so instead of showing the previous one. Opening a folder from a terminal link clears the old selection and filter. "New file" won't empty a file that already has that name, and copying a folder into itself is refused.

## 0.6.3 — one tab at a time, for real

- **Side by side is a pair, as in a browser.** With one tab at a time, a tab you drop onto the page (or Ctrl+Shift+D) makes a pair with the one you're on. A new tab, or a click on a tab outside the pair, shows that tab on its own; a click on either tab of the pair brings both back.
- **Closing side by side never closes a tab.** A pane's × takes it out of the pair and the tab keeps running. Closing a tab is in ⋯, the tab list and Ctrl+W.
- **Files always opens, in one place.** The Files button, the server's menu, a tab's menu, "Browse files in this folder", bookmarks and the command bar all go to the server's one Files tab, at the folder you asked for, instead of opening a second one or squeezing it in beside the others.
- **Fixed: Files not showing although its tab was picked.** Double-clicking a pane's title bar quietly made it fill the window, and later that pane covered everything else. With one tab at a time, double-click does nothing, and going to another tab always shows it.
- **New tabs show up in the list** after you drag a tab onto the page; before, they stayed missing until a restart.
- **Ctrl+click finds paths an agent prints from its own folder**, like `out/reports/summary.txt`: SSHeesh looks in the terminal's folder and the ones above it, in the folders your programs run in, and in your home folder.
- **Paths and links in a terminal are faintly underlined**, so you can tell they open with Ctrl+click (⌘-click on a Mac); pointing at one says so.
- **The Main menu button looks like a button** in the sidebar: it sits on a card of its own.

## 0.6.2 — no more stray numbers on Windows

- **No more "61;6;7;21;22;23;24;28;32;42c" or "32;29;29M" at the prompt on Windows.** Windows passes a terminal's replies and mouse reports on to ssh in pieces, and tmux on the server waited only 10 ms for the rest, so over Wi-Fi it sometimes gave up halfway and the rest showed up as text. With SSHeesh on Windows it now waits 100 ms; Esc still feels instant.
- **Clicks and drags during a reconnect no longer turn into text** in the next shell. When the connection drops, the terminal stops sending mouse and focus reports until tmux (or the program) asks for them again.

## 0.6.1 — tabs that belong to their server

- **Tabs look like they belong to their server.** Each server's tabs sit under a quiet "Tabs" heading and hang from a line that starts at the server's icon; the tab you're on is marked on that line. Servers are a little bigger and tabs a little smaller, so the list reads at a glance.
- **A terminal with an agent keeps its name**: "Terminal 2 (Claude Code)", "Terminal (Codex)", "Terminal (OMP)" for oh-my-pi. "Needs you" gets a line of its own, so the name isn't cut off.
- **New terminals open on the server you're on.** Splitting (Ctrl+Shift+D and Ctrl+Shift+E, ⌘D and ⇧⌘D on a Mac) opens a terminal on the same server right away instead of asking where to. On the main menu, Ctrl+Shift+T (⌘T) opens one on the server you were on last; before, it did nothing.
- **"Show me" no longer closes the hello.** It plays the feature right there, so you can look at each one and then choose. "Your own colors and keys" opens the page to set them up, with a way back.
- **The tour looks like SSHeesh**, with made-up but real-looking files and code. In "Find anything" the command bar no longer slides off the edge of the picture.

## 0.6.0 — a calm window for your servers

SSHeesh now works like a browser for your servers: each server is like a site, with its tabs right under it. The first time you open this version, a short hello shows what changed, and every choice you made before stays.

### Tabs under their server
- **Every server's tabs sit under it in the sidebar**: terminals, files, stats and AI agents. Only one server is on screen at a time, and clicking a server takes you back to the tab you were on there. Prefer a strip along the top? Settings → Layout.
- **Agents show up by name**, on every server: a tab running Claude Code, Codex, OpenCode or oh-my-pi is called after it, and says **Needs you** when it waits for an answer.
- **Drag a tab onto the page** to see two at once, dropping it where you want it. Drag a pane's title bar back onto the list, or click its "Back to its own tab" button, to make it a tab again. **Ctrl+Shift+S** (⇧⌘S) switches between one tab at a time and side by side; right-click a tab to show it beside or below the one you're on.
- **Reopen the tab you closed** with Ctrl+Shift+Z (⇧⌘T), or from the main menu.
- **Shift+click a server** to open it in a window of its own.
- One tab at a time is the new starting point for new users; the hello offers side by side.

### The main menu
- **The logo at the top of the sidebar opens the main menu**, a start page like a browser's new tab: a search field, your servers as tiles, the agents at work on any of them, and the tabs you closed lately.
- **Server icons say what a server is for**: the first time it connects, SSHeesh sees whether it serves a website, runs a database or hosts Docker containers, and picks the icon. Every server also gets a color of its own, so they're told apart at a glance. Pick another icon, or **your own picture**, from the server's menu.

### Make it yours
- **A new hello.** Your servers first, then one page to make SSHeesh yours with a live preview of the app beside it, then an optional one-minute tour of the best tricks. "Hide names" is there from the first second, in case you're sharing your screen.
- **Edit any theme down to every color**: start from a built-in theme, then change colors with a picker, hex values, a palette and transparency. SSHeesh warns when text gets hard to read. Share a theme as text, and import one.
- **Your own keyboard shortcuts.** Settings → Keyboard lists them all; click one and press new keys. Keys the terminal needs can't be taken.
- **Tips** appear the first time you meet a feature, one at a time, and never take your keystrokes. Settings → About turns them off, shows the welcome again or starts the tour.

### Files
- **Markdown files open formatted** in the preview, with a Preview / Source switch. Links open in your browser; images aren't loaded.
- **Bookmarks, places and recent folders sit behind one button** instead of a column.
- **Ctrl+click a path in a terminal** now always opens it beside the terminal, also when you work with one tab at a time.

### Quieter and clearer
- **One top row** with the server's name and address (click it for the server's tools), Files, Tools, side by side and Settings. "Connected" no longer shows all the time; only trouble does.
- **On Windows, SSHeesh draws its own title bar** and gives the space to your work. Hovering maximize opens Snap Layouts. Settings → Layout → "Use the Windows title bar" brings back the system's.
- **Menus and dialogs are solid**, never see-through over your text. A theme of your own can make them translucent.
- **Text on accent buttons is dark**, and readable (7:1 instead of 2.7:1). Light theme status colors are darker, so warnings read as small text too. Orange and pink are gone from the accents: they looked like warnings.
- **An optional red or yellow line** along the top of the window for servers labeled Production or Staging.
- **The command bar moved to Ctrl+Shift+L** (Ctrl+Shift+K still works), and to ⌘L on a Mac, where **⌘K now clears the terminal**, as in other Mac terminals. Snippets say which server they run on.
- **Shortcuts work on any keyboard layout**, Russian or German included.

### Faster
- **Folders open in about one network round trip.** Every request to a server costs about 20 ms less, and background updates (stats, agents, containers) no longer hold up the folder you're opening: on Windows that could take most of a second.
- **Folders you just saw open instantly** and refresh in the background, and a folder starts loading when you point at it.
- **Big folders sort about 20 times faster**, and typing in the filter only filters.
- **SSHeesh starts faster**: Settings, the hello, the tour and the Markdown preview load the first time you open them, and saving your tabs waits for a quiet moment instead of writing on every change.
- Each server keeps its own layout, so arranging, filling the window or "Terminal and files side by side" on one server leaves the others as they were.

### Also in this version
- **The app icon fills its tile on Windows and Linux**, as other apps' icons do, instead of looking a size smaller in the taskbar. macOS keeps the icon drawn on Apple's grid, which leaves the margin the Dock expects.
- **The portable Windows app is just `SSHeesh.exe`** on the release page. A copy you already have keeps its name when it updates.
- **On a Mac, saved passwords stop asking for your Mac's password after every update.** Every macOS build is now signed with the same certificate, so macOS knows an update is the same app. Updating to 0.6.0 asks one last time: click **Always Allow**.
- **Clean up temporary files** in "What's using the disk": pick how old they must be (a day, a week or a month) and see what that frees. Only files in /tmp and /var/tmp that nothing has opened or changed for that long; sockets like tmux's, services' private folders and display lock files stay.

## 0.5.1 — real tabs

- **Tabs you can move and close.** In the Tabs layout every terminal and file manager of the server is a tab: drag one to move it, close it with its × or a middle click, or right-click for "Close other tabs" and "Close tabs to the right". The + next to them opens a new terminal or file manager.
- **Ctrl+Tab and Ctrl+Shift+Tab** go to the next and previous tab (side by side: the next pane). **⌘T / Ctrl+Shift+T** opens a new terminal.
- **A tab keeps its name.** Closing "Terminal 2" no longer renames "Terminal 3"; the next new terminal takes the free number.
- **Stats stay at the bottom.** They're no longer a tab or a button at the top, and a server's workspace no longer opens a Stats pane: the vitals bar shows them, and clicking it opens the full view (click again to go back, in the Tabs layout).
- In the Tabs layout, a pane's title bar no longer offers to split or fill the window.

## 0.5.0 — commands and tunnels

### Snippets and a sharper command palette
- **Snippets: commands you keep and run again.** Leave blanks in them, like `{{service}}` or `{{lines:100}}`, and SSHeesh asks for them each time; `{{container}}` lets you pick one of the server's containers. They run in the terminal of the server you're looking at. A few useful ones are there to start with.
- **Narrow the palette down** (⌘K / Ctrl+Shift+K) by typing `srv:` for servers, `cmd:` for snippets, recipes and server tools, `file:` for bookmarked and recent folders, or `set:` for settings.

### Recipes that explain every command
- **Eight step-by-step guides**: log in with a key and turn passwords off, turn on the firewall, stop password guessing with fail2ban, install security updates automatically, use your own user instead of root, install Docker, add swap, and put a web app behind HTTPS with Caddy.
- **Every command comes with a sentence saying what it does.** Commands go into the terminal without pressing Enter, so you run each one yourself. Steps that could lock you out say so first, check that you can still log in, and say how to undo them.
- Commands for Debian and Ubuntu or for Fedora and RHEL, picked from what the server runs. Findings in the security check-up link to the recipe that fixes them.

### The server's web apps in your browser, and saved tunnels
- **Web apps on this server**: SSHeesh finds what the server serves (Grafana, a dev server, a Docker app) with its page title. Click Open and it's in your browser at `localhost`, through your SSH login, without opening anything to the internet.
- **Saved tunnels** bring a server's port (or a SOCKS proxy) to this computer, with a switch for each. They reconnect on their own when the connection drops, and the ones that were on start again when SSHeesh opens.

### Terminal
- **Ctrl+click a file path in the output** (⌘-click on a Mac) to open it in the file manager beside the terminal, with the file picked out and shown. Paths like `src/main.rs:12` and `./notes.md` work too, from the folder the terminal is in. Ctrl+click a web link to open it in your browser.
- **A scrollbar**, also for the history of server terminals, which lives in tmux on the server. Drag it, click above or below it, or press Shift+Page Up and Shift+Page Down. Typing while you're scrolled back takes you back to the prompt.
- **The server's welcome message** (motd) shows when a new session starts, as it does when you log in with ssh.
- **Resizing no longer makes the text jump.** The terminal takes its new size once you stop dragging, instead of redrawing on the server at every step.
- On Windows, connecting no longer types `61;6;7;21;22;23;24;28;32;42c` into the shell.

### Tabs or side by side
- **Terminal, Files and Stats switch on and off** at the top: with only Terminal on, the terminal fills the window; with Terminal and Files on, they share it. Switching one off keeps it running.
- **Or use them as tabs**: one fills the window at a time, and a second terminal gets a tab of its own. Pick it in the welcome or in Settings → Layout.

### File manager
- **Folders open much faster on Windows**, and big folders faster everywhere. SSHeesh stays signed in to the server between clicks instead of logging in again for every folder (Windows can't share one connection the way macOS and Linux do). Folders you've seen show up at once while they refresh, the folder under the pointer loads before you click it, and a folder with thousands of files only draws what's on screen.
- **Click any folder in the address bar** to go there; click the current folder or the space after it to type a path.
- **A `..` row** at the top of every folder goes up one.
- **Back and Forward** with the mouse's side buttons, Alt+← and Alt+→, and a Forward button.
- **Bookmarks on the left or the right**: Settings → Layout.

### Fixed
- "What's using the disk" promised far more from removing unused Docker images than it frees, and kept promising it after you'd removed them: Docker counts layers those images share with ones in use. It now counts only what the cleanup really removes, and leaves the card out when no image is unused.
- Drop-down lists on Windows showed white text on a white background.
- Picking an icon for a new server opens the icons under its name instead of a pop-up over the colors.

## 0.4.2 — the portable app updates itself

- **The portable Windows app updates itself**, like the installed one: it downloads the new version, checks its signature, takes its place, and asks you to restart. Your servers and settings stay put. This works from 0.4.2 on, so getting 0.4.2 itself is one last manual download.
- The security check-up and "What's using the disk" windows have a close button.

## 0.4.0 — know your server

### A security check-up
- **One click checks a server's security** without changing anything: password login, root login, ports open to the internet, the firewall, Docker ports that slip past ufw, automatic updates, protection against password guessing, and updates waiting for a restart.
- **Packages with known holes.** The check-up lists installed packages that have security fixes waiting, with their CVE numbers when the system knows them, and flags ssh, OpenSSL, sudo and the kernel. It asks the server's own package manager, so your package list goes nowhere.
- **Each finding says why it matters** in plain words, problems first. Where there's a fix, it's a command you can copy or paste into the server's terminal, and nothing runs until you press Enter.
- Find it in Stats, by right-clicking a server, or by searching for "security" (⌘K / Ctrl+Shift+K).

### What's using the disk
- **How full each disk is, and the biggest folders.** Click a folder to look inside, or open it in Files.
- **Docker's images, containers, volumes and build cache**, plus the system journal and package caches.
- **Safe cleanups** that say what they remove and roughly how much they free, as commands you copy or paste into the terminal. SSHeesh never deletes anything on its own, and doesn't offer to delete Docker volumes, which hold data.

### Start an AI agent where you are
- **The logos of the agents a server has** (Claude Code, Codex, OpenCode, oh-my-pi) sit in the terminal's title bar. Click one to start it in the folder you're in. If the terminal is busy with something else, the agent starts in a new terminal beside it, in the same folder.

### Terminals made for AI coding agents
- **Claude Code, OpenCode and other full-screen programs get full color.** Servers now know your terminal shows millions of colors, so programs stop falling back to 256.
- **Esc works right away**, also on servers with an older tmux, which waited half a second for more keys. Stopping an agent feels instant.
- **Shift+Enter starts a new line** in Claude Code, OpenCode and Codex instead of sending your message. In a plain shell it still runs the command, like Enter.
- **Icons in oh-my-posh and Starship prompts show up** instead of empty boxes: SSHeesh brings the Nerd Fonts symbols along.
- **Emoji take two cells**, as the server counts them, so the cursor no longer drifts after one.
- **Draw with the GPU** in Settings → Terminal: smoother for programs that redraw a lot, and box lines join up. On by default on Windows.

### Copy and paste
- **Selecting text copies it**, in server terminals too. So do the copy commands of Claude Code, OpenCode and vim. Turn it off in Settings → Terminal.
- **Ctrl+C copies when text is selected**, as in Windows Terminal; with nothing selected it stops the running command, as always. Ctrl+Shift+C and Ctrl+Shift+V always copy and paste.
- **Pasting on Windows.** Ctrl+V pastes, and so does clipboard history (Win+V), which presses Ctrl+V for you. Before, it sent a control key to the server instead.
- A server can put text on your clipboard but never read it.

### See uploads and downloads
- **A card in the corner for every upload and download**: how much is done out of how much, the speed, and an X to stop it. Stopping leaves nothing half-done behind, on the server or on your computer.
- An upload that gets cut off no longer leaves a broken file in place of the one that was there.
- The drop-to-upload window closes as soon as you press Upload; the card shows how it goes.

### Fixed
- A file preview no longer spills out of a narrow Files pane: it takes the whole pane until there's room for both. The wide bookmarks column waits for room too, and the status bar stays on one line.
- The vitals bar keeps its buttons in a narrow window, and toasts sit above it instead of covering it.
- Settings' close button stays put while you scroll.
- In compact mode the toolbar waits a moment before sliding in, so reaching for a pane's buttons doesn't cover them. Panels that slide in have an edge line.
- A server's card in the icon rail no longer says it isn't open when Files or Stats is.
- The Compact mode switch in the welcome no longer gets squeezed by its description, and the welcome's choice buttons don't stretch across.
- The Add server window shows that there's more below.

## 0.3.5 — live servers

### See how your servers are doing
- **Small CPU and memory meters under every open server** in the sidebar. They come from the same numbers as the vitals bar, and servers you haven't opened aren't asked for anything.
- **A warning line when a disk or memory is nearly full**, like "Disk 91% full", so you notice before something breaks.
- **When the sidebar is folded into icons**, each open server shows its load on its icon. Pick the style in Settings → Layout → Server load, or in the welcome's Layout step: Frame (the default), Bars, Pulse, Count, or Off.
- **Point at a server icon** for a card with its address, how many panes are open, CPU, memory, disk and uptime.

### Fixed
- **"Remember password" works after a restart.** The password went into your keychain, but SSHeesh forgot it had saved it and asked again next time. Servers you added before this update find their saved password on the next connect, so there's no need to add them again.

## 0.3.4 — drop files anywhere

- **Drop files on a server's terminal to upload them.** SSHeesh asks where to put them, starting with the folder that terminal is in, and you can change it before uploading.
- **Drop files on a file manager** and they go straight into the folder it has open, on a server or on this computer.
- Dropping files on this computer's terminal types their paths, like any terminal app.
- While you drag, the pane under your files lights up and says what will happen.
- The **Root** place is now called **Disk**, so it doesn't read like the root user's folder. Home's tooltip shows its real path (`/root` when you sign in as root).
- ssh's notes about its shared connection ("Shared connection to … closed.") no longer show up in terminals or error messages.

## 0.3.3 — set it up your way

### A guided setup
- **The welcome walks you through making SSHeesh yours.** Colors and accent; the terminal's color scheme, font, text size and cursor; the layout (server list as names or icons, which side the sidebar sits on, the bookmarks column, vitals, compact mode); and how it behaves (reconnecting, "Needs you" alerts, highlighting, the logo). A live preview of the app shows every choice as you make it. Skip any step, or the whole thing.

### What's new, right in the app
- **After an update, SSHeesh shows what changed**, including every version you skipped. See it again any time in Settings → About, or search for "What's new".

## 0.3.2 — friendlier and tidier

### A proper hello
- **A short welcome on first launch.** Pick a theme and an accent, choose which servers from `~/.ssh/config` to bring along, and three tips worth knowing. Every step can be skipped, and everything in it can be changed later in Settings.

### Fits any size
- **Pane title bars keep their Close button**, however many panes you open. In narrow panes the other buttons fold into a ⋯ menu, and labels shorten before buttons disappear.

### A tidier file manager
- **Take places out of the column.** Hold a place, bookmark or recent folder and drag it out of the column to remove it. Right-click the column to tick which places show, or bring them all back.
- **A New menu** (the + button): a new file, a new folder, or an archive of what you selected (or of everything here) as a `.tar.gz`. Right-click any file or folder to archive it too.
- **A toolbar that fits.** In a narrow file manager the address bar keeps its room; the filter, bookmark, upload and refresh buttons step aside into the ⋯ menu, which always has them all.
- "Show hidden files" moved from the toolbar to the ⋯ menu and the right-click menu.

### Also
- **The logo moved to the bottom of the sidebar**, bigger, with the version next to it. On a Mac it no longer sits under the window buttons. Click it for About.
- **A calmer top bar.** The layouts and vitals buttons are gone: layouts live in Settings and the command palette, and the vitals bar has its own close button (⌘J or Ctrl+Shift+J brings it back).

## 0.3.0 — make it yours

A big one. SSHeesh is about a terminal you can shape to the way you work, and this release adds a lot of that, plus a much friendlier way to add servers, and guard rails for the servers that matter.

### Make it yours
- **Server icons and colors.** Pick an icon and a color for every server, when you add it or with a right-click.
- **A narrow sidebar.** Drag the sidebar's edge in and the server list folds into a rail of icons. Drag it out again for names.
- **Compact mode** (⇧⌘M or Ctrl+Shift+M). The sidebar, toolbar and vitals step aside; point at the window's edge and they slide back in.
- **Light by day, dark by night.** Let the theme follow your system, with a light and a dark theme of your choice.
- **Interface size**, separate from the terminal's font size.
- **Fade the panes you're not using**, so it's obvious where you're typing.
- **Search in Settings.** Type "font" or "reconnect" and jump straight to it.
- **A logo that winks.** The `>_<` mark now sits in the sidebar and on empty panes, and blinks at you now and then. Prefer it still, or gone? Settings → Appearance.
- Flip through themes with the arrow keys, and turn animations off if you like things calm.

### Easier every day
- **A new Add a server window.** Paste anything: `root@1.2.3.4:2222` or a whole `ssh -p 2222 -i key user@host` command, and the fields fill in. Your keys in `~/.ssh` and key managers like 1Password and Bitwarden are listed for you.
- **Test before you add.** One button checks that the server answers, shows its fingerprint the first time, signs in, and tells you whether `tmux` is installed (with the command to install it if not).
- **Passwords.** Sign in with a password, and choose whether SSHeesh remembers it. Remembered passwords live in your system keychain (Keychain, Credential Manager or Secret Service), never in SSHeesh's own files.
- **Highlighting in terminal output.** Errors in red, warnings in yellow, and your own words or regular expressions in the color you pick.
- **"Needs you" alerts.** When an AI coding agent or any program in a terminal waits for an answer, or a long run goes quiet, the pane and the sidebar say so, and you get a system notification if SSHeesh is in the background.
- **While you were away.** After a dropped connection, a card shows what the server printed in the meantime, with errors counted and marked.
- **You choose which ~/.ssh/config servers to add.** On first launch SSHeesh asks instead of adding all of them, and new ones later get a quiet note. Change your mind in Settings → Layout.
- **Remove or hide servers.** Right-click a server you added to remove it, or one from `~/.ssh/config` to hide it.
- **A portable Windows app.** One `.exe` to run without installing. Your servers and settings stay in `%APPDATA%` either way.
- **The window comes back the way you left it**, size and place, and folded panels unfold to the width they had.
- **Open in main terminal.** Right-click a folder in the file manager to `cd` the terminal you're already using there.
- New terminals opened next to files or stats go on the left.
- The bookmarks column in the file manager is narrow by default and looks cleaner.
- Empty spots explain what to do next, like how to install Docker on a server that doesn't have it.

### Safer
- **Prod, Staging and Dev labels.** A colored tag and frame, everywhere the server shows up.
- **A clear question for new servers.** The first connection shows the server's fingerprint in a card instead of ssh's yes/no prompt. If a server's identity ever changes, a red warning shows the old and new fingerprints and doesn't connect unless you say so.
- **Streamer mode** (⇧⌘H or Ctrl+Shift+H). Hides server names, addresses, IPs and user names everywhere, terminal output included, for streams and screen shares.
- **Privacy page** in Settings: everything SSHeesh connects to, which is your servers and GitHub for updates. No account, no analytics.
- When the connection drops, SSHeesh now asks before reconnecting by default. Settings → Terminal switches it back to automatic.

### Coming next
- 0.3.2 tidies up the file manager and adds a first-launch welcome. See the [roadmap](README.md#roadmap) for what follows.

### Fixes
- The sidebar and the bookmarks column can be dragged narrower again; the drag used to get stuck.
- The macOS install guide covers macOS 15 and newer, where right-click → Open no longer works, and there's a one-line Terminal installer that skips the security prompt.

## 0.1.0 — first preview

The first public build. It's early and rough: expect bugs, and please [report them](https://github.com/footprintsntrails/ssheesh/issues/new/choose).

### Terminals
- Sessions survive network drops. On servers with `tmux`, reconnecting lands you back in the same shell with everything still running.
- Choose what happens when the connection drops: reconnect automatically, show a Reconnect button, or stay quiet.
- The status face tells you how a session is doing: `>_` connected, `>_<` reconnecting, `x_x` couldn't connect.
- Nine color schemes, font, size, line height, cursor and padding.

### Containers
- Expand a server in the sidebar to see its Docker and Podman containers, grouped by Compose project.
- Open a shell inside a container, follow its logs, start, stop or restart it.

### Files
- Browse a server's files with an address bar you can type into, places, bookmarks and recent folders.
- Preview and edit text files, upload by dragging files in, download files and whole folders.

### Stats
- A one-line vitals bar (CPU, memory, network, disk) and a detailed view with load, traffic and every disk. Nothing to install on the server.

### Workspace
- Split panes, drag them around by their title bar, resize any edge, fill the window with one pane.
- Command palette, keyboard shortcuts, sidebar on either side.
- Four app themes, accent colors, spacing and corner settings.
- Updates install themselves; you choose automatic, ask first, or never.
