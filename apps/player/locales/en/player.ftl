## Messages

problem = Problem: { $text }
saved = Saved: { $slot }
loaded = Loaded: { $slot }
slot-chosen = Slot { $slot }
slot-auto = Automatic { $number }
slot-before-cheat = Before a cheat
slot-resume = Last moment
undone = Undone
nothing-to-undo = Nothing to undo
volume-now = Volume { $value } %
photo-saved = Picture saved: { $path }
theme-added = Theme added: { $name }
no-game-found = No game found.
games-added =
    { $count ->
        [one] { $count } new game added.
       *[other] { $count } new games added.
    }
files-damaged =
    { $count ->
        [one] { $count } file cannot be read.
       *[other] { $count } files cannot be read.
    }
game-stopped = The game stopped. { $reason }
stopped = The game stopped. Rewind, load a save or restart.
paused = Pause

## Library

add-games = Add games
settings = Settings
quit = Quit
files = Check the files
files-good = Every file is in order.
files-kept = Cartshard deletes no file.
files-lost = Games whose file is lost
file-missing = the file is no longer there
file-changed = the file holds something else now
file-damaged = the file cannot be read
files-unreadable = Files that cannot be read
files-copies = Same game in several files
search = Search
filter-all = All
filter-favourites = Favourites
favourite = Favourite
filter-recent = Recent
filter-unplayed = Not played
filter-works = Works
filter-stops = Stops
sort-by = Sort by
sort-name = Name
sort-last = Last session
sort-time = Play time
collection = Collection
collection-all = All games
collections = Collections
collection-new = New collection
collection-add = Add
library-empty = No game yet. Add a folder, a file or a ZIP. You can also drop it on this window.
first-title = Welcome to Cartshard
first-step = Step { $step } of 3
first-games = Where are your games? Choose a folder, a game or a ZIP. Your files stay where they are and never change. You can also do this later.
first-found = Games found: { $count }
first-lcd = LCD: like the console, with its green screen and its sound.
first-hd = HD: the same game with smooth outlines and a fuller sound.
first-later = Everything can be changed later in the settings.
first-next = Next
first-start = Start
play-time = { $minutes } min
sheet = Game sheet
notes = Notes
notes-hint = Passwords, maps, ideas
name = Name
year = Year
genre = Genre
art-picture = Choose a picture
art-no-picture = Without a picture
art-bezel = Choose a bezel
art-no-bezel = Without a bezel
name-needed = A name is needed.
play = Play
keep = Save
shortcut = Make a shortcut
shortcut-made = Shortcut made: { $path }
remove-game = Remove from the list
remove-game-help = Removing a game deletes neither its file nor its saves.
compatibility-unknown = Compatibility: not known yet
compatibility-works = Compatibility: works
compatibility-stops = Compatibility: stops
own-settings =
    { $count ->
        [one] { $count } setting of its own
       *[other] { $count } settings of its own
    }
own-settings-forget = Use the general settings
photos = Screenshots
folder-above = Folder above
folder-home = My folder
add-folder = Add this folder

## Game

resume-game = Continue where I stopped
start-again = Start from the beginning
continue = Continue
slots = Saves
replays = Replays
replay-record = Record from here
replay-help = A replay shows this game again exactly, with every button. Rewinding also removes the end of the recording.
replay-stop = Stop the recording
replay-end = Stop the replay
replay-cheat = with a cheat
replay-folder = Replays are kept here. To play another one, drop its file on the window.
replay-recording = Recording { $time }
replay-playing = Replay { $time }
replay-saved = Replay saved: { $path }
replay-ended = End of the replay. The game is where you left it.
replay-different = The replay stopped: its next picture is not the recorded one.
replay-needs-game = Open its game first, then drop the replay on the window.
leave-game = Leave the game
native-share = Native code: { $share } %
export = Export as an application
export-help = Makes a program of this game, with its sheet, theme, settings and controls. It runs on a PC without Cartshard.
export-personal = For your personal use only. The file contains the game, so it must not be shared.
export-now = Export
export-folder = Folder
exported = Exported: { $path }
package = Format
package-choose = Choose a package
package-needed = For another system, show the package of Cartshard made for it. It is Cartshard.exe for Windows, or Cartshard.AppImage for Linux.
package-wrong = This file is not a package of Cartshard.
make-one = Several games were found, so no application was made. Add one game at a time.
make-help = The game also becomes a program that opens it alone. Add one game at a time for this.
make = Also make an application
export-exists = another file already has this name: { $path }
export-folder-choose = Choose the folder
package-appimage = Linux (.AppImage)
package-exe = Windows (.exe)
empty-slot = Empty
lock = Lock
back = Back
help-choose = Choose

## Settings

page-game = Game
page-picture = Picture
page-filters = Filters
page-sound = Sound
page-controls = Controls
page-access = Accessibility
page-program = Program
text-size = Text size
menu-colours = Colours of the menus
menu-colours-dark = Dark
menu-colours-light = Light
high-contrast = High contrast
less-motion = No animation
for-all-games = For all games
for-this-game = Only for { $name }
profile = Profile
profile-lcd = LCD
profile-hd = HD
profile-custom = Custom
reset = Reset
reset-page = Reset this page
reset-all = Reset everything

resume = When a game starts
resume-ask = Ask
resume-always = Continue
resume-never = Start again
skip-start-up = Skip the start-up screen
auto-pause = Automatic pause
auto-save = Automatic save every
rewind-length = Rewind up to
fast-speed = Fast-forward
fast-speed-2x = 2×
fast-speed-3x = 3×
fast-speed-4x = 4×
fast-speed-fastest = Fastest
slow-speed = Slow motion

theme = Colour theme: { $name }
theme-bottom = Bottom of the picture: { $name }
theme-bar = Status bar: { $name }
theme-none = None
picture-mode = Picture mode
picture-mode-lcd = LCD, like the original
picture-mode-hd = HD
flat-shades = Flat shades (HD)
full-screen = Full screen
monitor = Monitor
picture-size = Picture size
picture-size-exact = Exact pixels
picture-size-full = Full height
bezel = Around the picture
bezel-sheet = Sheet
bezel-simple = Simple
bezel-none = Nothing
wait-for-screen = Follow the screen
smooth = Smooth motion
dark = Clearer motion
flashes = Soften flashes
dark-warning = The screen will flash 60 times a second. People sensitive to flashing light can have a seizure. It can also tire the eyes. The picture is also darker. It works on screens at 120, 180 or 240 Hz.
dark-accept = Turn on
grid = Pixel grid (LCD)
ghosting = Ghosting (LCD)
grid-hd = Pixel grid (HD)
ghosting-hd = Ghosting (HD)
shadow = Shadow of the pixels
flicker = Steady what blinks
scanlines = Lines of a television
glow = Glow of a television
curve = Curved screen
brightness = Brightness
contrast = Contrast
saturation = Saturation
gamma = Gamma
warmth = Warmth

sound-mode = Sound mode
sound-mode-original = Original
sound-mode-clean = Clean
sound-mode-hd = HD
hd-strength = Strength (HD)
room = Room effect (HD)
bass = Bass
treble = Treble
width = Stereo width
night = Night mode
volume = Volume
mute = Mute
menu-sounds = Sounds of the menus
channel-a = Channel A
channel-b = Channel B
channel-c = Channel C
background = In another window
background-continue = Continue
background-lower = Lower
background-stop = Silence

turbo-speed = Turbo speed
dead-zone = Dead zone of the stick
vibration = Vibration
run-ahead = Pictures in advance
opposites = Opposite directions

language = Language
times = Time of each stage
stage-input = Commands
stage-machine = Machine
stage-drawing = Drawing
stage-display = Display
language-en = English
language-fr = Français
bios-open = Open BIOS of Cartshard
bios-choose = Choose a BIOS file
bios-help = The open BIOS is enough for the games. Your own file is used at the next start of a game.
saves-choose = Choose the folder of the saves
saves-folder = Saves: { $path }
saves-moved =
    { $count ->
        [one] The saves are now in this folder. { $count } was copied, and nothing was deleted.
       *[other] The saves are now in this folder. { $count } were copied, and nothing was deleted.
    }
saves-missing = the folder of the saves is not there: { $path }
saves-wrong-name = The name of this folder cannot be kept in the settings.
backup-make = Make a backup
backup-restore = Restore a backup
backup-help = One file with your saves, sheets, cheats, themes and settings. The presets and the recordings are in it too, but never a game. Leave the game first. Restoring begins by keeping a copy of the files that it replaces.
backup-restored = The backup is restored. What was there before is in { $path }
backup-wrong = this file is not a backup of Cartshard, or it is damaged
report = Problem report
report-help = Read this text before you share it. It has versions, settings, errors and the fingerprint of the last game. It holds no game, no save and no picture. Nothing is sent: Cartshard only makes a file.
report-save = Save to a file
folder-use = Use this folder
data-folder = Pictures, replays and game sheets: { $path }

## What each option does, shown when it is selected

resume-help = What to do when you left this game in the middle.
skip-start-up-help = The game starts at once, without the screen of the console.
auto-pause-help = Pauses when you change window or unplug a pad.
auto-save-help = Saves on its own while you play. 0 turns it off.
rewind-length-help = How far back you can go. 0 turns the rewind off.
fast-speed-help = How fast the game goes during a fast-forward.
slow-speed-help = How fast the game goes in slow motion.
picture-mode-help = LCD keeps the original pixels. HD makes the outlines smooth.
full-screen-help = The picture covers the whole screen.
monitor-help = The screen used by the full screen. 0 is the one of the window.
picture-size-help = Exact pixels are the sharpest. Full height is the largest.
bezel-help = What is drawn around the game.
wait-for-screen-help = Never shows two halves of different pictures.
smooth-help = The game follows your screen. Its speed changes by 0.5 % at most.
dark-help = A dark picture between the others. Needs 120 Hz or more.
brightness-help = Makes the whole picture lighter or darker.
contrast-help = Sets light and dark further apart, or closer.
saturation-help = Makes the colours stronger or softer.
gamma-help = Changes the shades in the middle, not black or white.
warmth-help = More orange, or more blue.
flat-shades-help = In HD, patterns of dots become one plain shade.
grid-help = In LCD, thin lines between the pixels.
grid-hd-help = In HD, thin lines between the pixels.
ghosting-help = In LCD, what moves leaves a trace, as on the console.
ghosting-hd-help = In HD, what moves leaves a trace, as on the console.
shadow-help = A soft shadow under the dark pixels.
flicker-help = Objects that blink stay visible.
scanlines-help = Dark lines, as on an old television.
glow-help = Light parts shine around them.
curve-help = A rounded picture, as on an old television.
sound-mode-help = Original is the sound of the console. Clean is softer, HD fuller.
hd-strength-help = How much the HD mode changes the sound.
room-help = In HD, how much the sound fills a room.
bass-help = Low sounds, louder or quieter.
treble-help = High sounds, louder or quieter.
width-help = 0 % is the same sound in both ears.
night-help = Loud sounds get softer, and quiet ones louder.
volume-help = The game and the sounds of the menus.
mute-help = No sound at all.
menu-sounds-help = Short sounds when you move and choose in the menus.
channel-a-help = The first voice of the sound chip.
channel-b-help = The second voice of the sound chip.
channel-c-help = The third voice of the sound chip.
background-help = The sound of the game while you use another window.
turbo-speed-help = How many times a second a turbo button presses.
dead-zone-help = How far the stick must move before it counts.
vibration-help = The pad vibrates on loud noises.
run-ahead-help = Hides the delay of a game. Use the lowest number that works.
opposites-help = Left and right, or up and down, can be pressed together.
menu-colours-help = Beige, or dark green.
text-size-help = The size of everything in the menus.
high-contrast-help = Menus in black, white and yellow.
less-motion-help = Nothing moves by itself in the menus.
flashes-help = Sudden jumps of light appear slowly. Some flashes can remain.
times-help = Shows above the game how long each step of a picture takes.
language-help = The language of the menus.

## The commands, shown when a game starts

reminder = Commands
reminder-move = Move

## Assignments

assign = Keys and buttons
keyboard = Keyboard and mouse
any-pad = All pads
side-up = Up
side-down = Down
side-left = Left
side-right = Right
stick = Stick: { $side }
stick-press-left = Left stick
stick-press-right = Right stick
pad-cross = Cross
pad-circle = Circle
pad-square = Square
pad-triangle = Triangle
combine = A key keeps its other actions
layouts = Ready-made layouts:
layout-usual = Usual
layout-left = Left hand
layout-right = Right hand
press-once = Press once
press-once-help = Press once: the action stays on until the next press, instead of being held.
press-now = { $action }: press a key or a button now. Escape cancels.
turbo = Turbo { $button }
do-menu = Menu
do-pause = Pause and play
do-rewind = Rewind (held)
do-fast-forward = Fast-forward (held)
do-fast-forward-switch = Fast-forward (on or off)
do-slow-motion = Slow motion (on or off)
do-next-frame = Next frame
do-save = Save
do-load = Load
do-next-slot = Next slot
do-previous-slot = Previous slot
do-undo = Undo the last load or save
do-restart = Restart the game
do-screenshot = Screenshot
do-full-screen = Full screen
do-louder = Louder
do-quieter = Quieter
do-mute = Mute

## Themes

copy = Copy
change = Change
delete = Delete
cancel = Cancel
shade-1 = Light
shade-2 = Medium light
shade-3 = Medium dark
shade-4 = Dark
close-shades = Two shades are hard to tell apart.
share-themes = To share a theme, send its file from this folder. To add one, drop its file on this window.
presets = My presets
preset-save = Save this look
preset-added = Preset added: { $name }
share-presets = A preset keeps the themes, the filters and the colours. To share one, send its file from this folder. To add one, drop its file on this window.
retroarch-choose = Choose a RetroArch filter
retroarch-none = No RetroArch filter
retroarch-used = RetroArch filter: { $name }
retroarch-help = A .slangp file, made for RetroArch. It takes the place of the grid, the shadow and the television effects. It holds code for the graphics card: choose only one that you trust.
retroarch-refused = This RetroArch filter cannot be used: { $text }
theme-new = My theme
theme-one-colour = Four shades of this colour
theme-codes = Use these codes
palette-open = Open a palette (.hex or .gpl)
palette-wrong = No colour was found. A colour is written like this: #F0785F.

## Cheats

cheats = Cheats
cheats-none = No cheat yet. The search below helps you find one.
cheats-on = Cheats on: { $count }
cheat-imported = imported
cheat-share = Export
cheat-value = Value to keep
cheat-add = Keep this cheat
cheats-import = Import cheats
cheats-import-help = These cheats are for this game. They stay off until you turn them on, and replace none of yours. This does not prove that they work.
cheats-accept = Add these cheats
cheats-export = Export the chosen cheats
cheats-need-game = Open the game first, then add its cheats.
cheats-other-game = These cheats are for another game, or another version of it.
cheats-wrong-file = This file does not hold cheats of Cartshard.
finder = Find a number
finder-help = Start, then play until the number changes. Come back and say what happened. Repeat until few places are left.
finder-start = Start a search
finder-again = Start again
finder-left = Places left: { $count }
finder-lower = It is lower
finder-higher = It is higher
finder-same = It is the same
finder-changed = It changed
finder-exact = It is this number
finder-use = Use this one
