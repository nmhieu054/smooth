# Changes

What is under a version here becomes the text of its release, and what the program shows before it updates. So it is written for
those who use Smooth: what they will notice, in plain words.

## 0.6.1

### New

- The bar can stand upright at the right edge of the screens besides the main one, with all its islands. Choose *On the right* under
  *On the other screens* on the *Bar* page of the settings.
- The interface is all in English or all in Vietnamese, never a mix. Choose under *Language* on the *General* page. Polish is gone.
- An island for the graphics card: how much it does, with its temperature, clocks, fan and power in the panel.
- The panels of processor, memory, disks and network have charts and more to read: temperature, clock, cached memory, reading and
  writing, ping, signal and address. The temperature of the processor needs HWiNFO, with its *HWiNFO Gadget* reporting on.
- Vietnamese is understood when typing: “hẹn giờ 10” in the search starts a timer, and “ngày mai” or “thứ sáu” work when adding to the
  calendar.
- The panel of the speakers says when they were tuned last, and has a button that restarts the sound.

### Better

- Processor, graphics card, memory and network look the same on the bar: a ring, and one number.

## 0.6.0

### New

- The quick settings can be arranged. Drag a part to another place, or out of the panel to hide it. The pen at the bottom shows what is
  hidden, six new parts among it: clipboard, display settings, Task Manager, lock, keyboard and speakers.
- Clear glass: what is behind it can be seen through it, and it has no line around it. Choose *Trong* as the *Background* under *Look* in
  the settings. *Tint* says how clear it is. Over a page full of text a little more tint makes the panels easier to read.

### Better

- The arrow beside the clock opens its list above the bar, and the clock stays in sight. With the arrow there, the quick settings leave
  those programs out.
- *Clear everything* stands beside the heading of the notifications when they are the only list in the home panel.
- White text is easier to read when there is a white window behind dark glass.

## 0.5.0

The first version of this fork. It has everything of Smooth 0.4.1, what was added to the original since then, and this:

### New

- The clock and status can sit in the right corner, with the other islands in the middle. Set `status_in_corner = true` under `[bar]` in
  `config.toml`.
- What stands beside the clock can be arranged: drag things to another place, off the bar to hide them, and icons of programs down from
  the list of those in the background. The settings have a switch for each, under *Bar*.
- An arrow beside the clock opens the programs in the background. Shift and a right click on an icon leaves it out of that list; the
  program goes on running.
- With the status in the corner, a click on the clock opens the home panel right there, and the pill opens only the music.
- The bar can be as large to the eye on every screen, whatever their pixels. Set `same_size = true` under `[general]`.
- Islands for a FuryCube F75 keyboard and for a pair of speakers. They need the service of the F75 app, whose folder goes into `desk` under
  `[feeds]`. Without it they stay off the bar.

### Better

- The home panel is taller where the screen has room: seven notifications instead of three.
- Icons in the corner are of one size.
- The whole row of a switch in the settings lights up and can be clicked.
- Only the list changes when you go to another tab.
- Programs you install or remove appear in Start and in search, or leave it, without a restart.

### Fixed

- Moving wallpapers, such as those of Wallpaper Engine, no longer stop while a panel is open.
- The music stays in the pill when another program says that it plays but not what.
- A panel opens at the first click after you used the bar on another screen.
- The bar takes its space again after Explorer has lost it.
- The bar comes out over maximized windows without a title bar, and is no longer kept away by windows that let clicks through.
- A screenshot flies into the pill only once.
- The preview of the colour picker stays when the bar hides.
- Quick settings no longer show the brightness of another screen.
- Pinned profiles of a browser have their own picture and open with a click.
- Smooth no longer closes when you turn off *On every screen* from a side screen.

The last six of these, and the last three under *Better*, come from the [original](https://github.com/fursonek/smooth). Thank you to its author and to everybody who
sent a fix there!

## 0.4.1

### Fixed

- Maximized windows end where the bar begins. The space for the bar was not kept before, so it covered their edge.
- Pinned programs like Steam and Proton VPN have their icon back, and open with a click.
- Icons of programs in the background stay in the list. Some of them, Proton VPN for one, were gone after a moment.
- Windows of programs that run as administrator come back when you click them on the bar.
- Pins keep the order they have on the Windows taskbar, also when some of the programs are open already.
- Smooth no longer closes right after its start on some versions of Windows when there are a few notifications.
- The bar no longer waits for the Windows taskbar to answer. That could make it hang, most of all on older versions of Windows 11.
- Events that repeat every month show all their dates, and "the second Tuesday" or "the last working day" are understood.

### Better

- Win+B goes to the icons of programs in the background. The arrow keys move between them, and Shift+F10 or the menu key opens their
  menu.

Most of this comes from people who found the cause or sent the fix. Thank you @sakazux, @sh-ayu, @pyrosensei, @pabloescobar-reborn,
@sivasaiboggu and @MortezaFp!

## 0.4.0

### New

- Win+V opens what you copied: texts, links, colours, files, and pictures large enough to see. Type to search, and Enter puts it
  right where you were typing. What you need often can be kept for good.
- A screenshot flies into the pill and waits there for a few seconds. Drag it into a chat or a folder, or point at it for a closer
  look and draw on it. It goes away by itself and stays in the list. If you would rather not see it, there is a switch under
  *Settings → Notifications*.
- Everything in the list can be dragged out into any program.

### Better

- The bar no longer comes out over a game or a video in full screen when the pointer gets to the edge of the screen.

## 0.3.1

### Better

- A program started from Start, from search or from the bar has the keyboard at once. Before, you often had to click into it first,
  most of all with browsers.

## 0.3.0

### New

- The menu of an app in Start and in search opens the location of its file, and uninstalls it after a question. Apps from the Store
  also have a way to their settings there.
- The menu of an app on the bar opens the location of its file too.

### Better

- Menus over a panel are frosted, so that the text under them no longer shines through.

## 0.2.0

The first version to download, and the first that can replace itself with the next one.

### New

- Smooth looks for new versions. The pill says when there is one, a click shows what is new, and one more click brings it. If the
  new version does not start, the old one takes its place again.
- Windows can be moved by dragging their preview out of the bar, also to another screen.
- The agents of T3 Code can speak up in the pill when they need an answer. It is off until you switch it on under Notifications.
- Apps found by searching can be pinned to Start.

### Better

- Alt+Tab lays windows out wider than tall, so two or three of them are next to each other.
- A bar that hides comes back faster, and spreads out from where the pointer is.
- AI limits take less room: small rings on the bar, everything else after a click.
