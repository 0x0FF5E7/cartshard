## Messages

problem = Problème : { $text }
saved = Sauvegardé : { $slot }
loaded = Chargé : { $slot }
slot-chosen = Emplacement { $slot }
slot-auto = Automatique { $number }
slot-before-cheat = Avant une triche
slot-resume = Dernier moment
undone = Annulé
nothing-to-undo = Rien à annuler
volume-now = Volume { $value } %
photo-saved = Image enregistrée : { $path }
theme-added = Thème ajouté : { $name }
no-game-found = Aucun jeu trouvé.
games-added =
    { $count ->
        [one] { $count } nouveau jeu ajouté.
       *[other] { $count } nouveaux jeux ajoutés.
    }
files-damaged =
    { $count ->
        [one] { $count } fichier illisible.
       *[other] { $count } fichiers illisibles.
    }
game-stopped = Le jeu s'est arrêté. { $reason }
stopped = Le jeu s'est arrêté. Rembobine, charge une sauvegarde ou redémarre.
paused = Pause

## Library

add-games = Ajouter des jeux
settings = Réglages
quit = Quitter
files = Vérifier les fichiers
files-good = Tous les fichiers sont en ordre.
files-kept = Cartshard n'efface aucun fichier.
files-lost = Jeux dont le fichier est perdu
file-missing = le fichier n'est plus là
file-changed = le fichier contient autre chose maintenant
file-damaged = le fichier est illisible
files-unreadable = Fichiers illisibles
files-copies = Même jeu dans plusieurs fichiers
search = Chercher
filter-all = Tous
filter-favourites = Favoris
favourite = Favori
filter-recent = Récents
filter-unplayed = Jamais joués
filter-works = Fonctionne
filter-stops = S'arrête
sort-by = Trier par
sort-name = Nom
sort-last = Date
sort-time = Durée
collection = Collection
collection-all = Tous les jeux
collections = Collections
collection-new = Nouvelle collection
collection-add = Ajouter
library-empty = Aucun jeu pour l'instant. Ajoute un dossier, un fichier ou un ZIP. Tu peux aussi le déposer sur cette fenêtre.
first-title = Bienvenue dans Cartshard
first-step = Étape { $step } sur 3
first-games = Où sont tes jeux ? Choisis un dossier, un jeu ou un ZIP. Tes fichiers restent à leur place et ne changent jamais. Tu peux aussi le faire plus tard.
first-found = Jeux trouvés : { $count }
first-lcd = LCD : comme la console, avec son écran vert et son son.
first-hd = HD : le même jeu, avec des contours lisses et un son plus riche.
first-later = Tout peut être changé plus tard dans les réglages.
first-next = Suivant
first-start = Commencer
play-time = { $minutes } min
sheet = Fiche du jeu
notes = Notes
notes-hint = Mots de passe, plans, idées
name = Nom
year = Année
genre = Genre
art-picture = Choisir une image
art-no-picture = Sans image
art-bezel = Choisir un cadre
art-no-bezel = Sans cadre
name-needed = Il faut un nom.
play = Jouer
keep = Enregistrer
shortcut = Créer un raccourci
shortcut-made = Raccourci créé : { $path }
remove-game = Retirer de la liste
remove-game-help = Retirer un jeu n'efface ni son fichier ni ses sauvegardes.
compatibility-unknown = Compatibilité : pas encore connue
compatibility-works = Compatibilité : fonctionne
compatibility-stops = Compatibilité : s'arrête
own-settings =
    { $count ->
        [one] { $count } réglage à lui
       *[other] { $count } réglages à lui
    }
own-settings-forget = Utiliser les réglages généraux
photos = Captures d'écran
folder-above = Dossier au-dessus
folder-home = Mon dossier
add-folder = Ajouter ce dossier

## Game

resume-game = Continuer où je me suis arrêté
start-again = Recommencer au début
continue = Continuer
slots = Sauvegardes
replays = Enregistrements
replay-record = Enregistrer à partir d'ici
replay-help = Un enregistrement remontre cette partie exactement, avec chaque bouton. Rembobiner retire aussi la fin de l'enregistrement.
replay-stop = Arrêter l'enregistrement
replay-end = Arrêter la lecture
replay-cheat = avec une triche
replay-folder = Les enregistrements sont gardés ici. Pour en lire un autre, dépose son fichier sur la fenêtre.
replay-recording = Enregistrement { $time }
replay-playing = Lecture { $time }
replay-saved = Enregistrement gardé : { $path }
replay-ended = Fin de la lecture. Le jeu est là où tu l'as laissé.
replay-different = La lecture s'est arrêtée : l'image suivante n'est pas celle enregistrée.
replay-needs-game = Ouvre d'abord son jeu, puis dépose l'enregistrement sur la fenêtre.
leave-game = Quitter le jeu
native-share = Code natif : { $share } %
export = Exporter en application
export-help = Fait de ce jeu un programme, avec sa fiche, son thème, ses réglages et ses commandes. Il fonctionne sur un PC sans Cartshard.
export-personal = Pour ton usage personnel seulement. Le fichier contient le jeu et ne doit pas être partagé.
export-now = Exporter
export-folder = Dossier
exported = Exporté : { $path }
package = Format
package-choose = Choisir un paquet
package-needed = Pour un autre système, montre le paquet de Cartshard fait pour lui. C'est Cartshard.exe pour Windows, ou Cartshard.AppImage pour Linux.
package-wrong = Ce fichier n'est pas un paquet de Cartshard.
make-one = Plusieurs jeux ont été trouvés, donc aucune application n'a été créée. Ajoute un seul jeu à la fois.
make-help = Le jeu devient aussi un programme qui l'ouvre seul. Ajoute un seul jeu à la fois pour cela.
make = Créer aussi une application
export-exists = un autre fichier a déjà ce nom : { $path }
export-folder-choose = Choisir le dossier
package-appimage = Linux (.AppImage)
package-exe = Windows (.exe)
empty-slot = Vide
lock = Verrouiller
back = Retour
help-choose = Choisir

## Settings

page-game = Jeu
page-picture = Image
page-filters = Filtres
page-sound = Son
page-controls = Commandes
page-access = Accessibilité
page-program = Programme
text-size = Taille du texte
menu-colours = Couleurs des menus
menu-colours-dark = Sombre
menu-colours-light = Clair
high-contrast = Contraste élevé
less-motion = Sans animation
for-all-games = Pour tous les jeux
for-this-game = Seulement pour { $name }
profile = Profil
profile-lcd = LCD
profile-hd = HD
profile-custom = Personnalisé
reset = Réinitialiser
reset-page = Réinitialiser cette page
reset-all = Tout réinitialiser

resume = Quand un jeu démarre
resume-ask = Demander
resume-always = Continuer
resume-never = Recommencer
skip-start-up = Démarrage court
auto-pause = Pause automatique
auto-save = Sauvegarde auto
rewind-length = Rembobinage jusqu'à
fast-speed = Avance rapide
fast-speed-2x = 2×
fast-speed-3x = 3×
fast-speed-4x = 4×
fast-speed-fastest = Maximum
slow-speed = Ralenti

theme = Thème de couleurs : { $name }
theme-bottom = Bas de l'image : { $name }
theme-bar = Barre d'état : { $name }
theme-none = Aucun
picture-mode = Mode d'image
picture-mode-lcd = LCD, comme l'original
picture-mode-hd = HD
flat-shades = Teintes unies (HD)
full-screen = Plein écran
monitor = Écran
picture-size = Taille de l'image
picture-size-exact = Pixels exacts
picture-size-full = Toute la hauteur
bezel = Autour de l'image
bezel-sheet = Fiche
bezel-simple = Simple
bezel-none = Rien
wait-for-screen = Suivre l'écran
smooth = Mouvement fluide
dark = Mouvement plus net
flashes = Adoucir les flashs
dark-warning = L'écran va clignoter 60 fois par seconde. Une personne sensible aux flashs peut avoir une crise. Cela peut aussi fatiguer les yeux. L'image est aussi plus sombre. Fonctionne sur les écrans à 120, 180 ou 240 Hz.
dark-accept = Activer
grid = Grille de pixels (LCD)
ghosting = Rémanence (LCD)
grid-hd = Grille de pixels (HD)
ghosting-hd = Rémanence (HD)
shadow = Ombre des pixels
flicker = Stabiliser ce qui clignote
scanlines = Lignes de télévision
glow = Lueur de télévision
curve = Écran bombé
brightness = Luminosité
contrast = Contraste
saturation = Saturation
gamma = Gamma
warmth = Chaleur

sound-mode = Mode sonore
sound-mode-original = Original
sound-mode-clean = Propre
sound-mode-hd = HD
hd-strength = Force (HD)
room = Effet de pièce (HD)
bass = Graves
treble = Aigus
width = Largeur stéréo
night = Mode nuit
volume = Volume
mute = Muet
menu-sounds = Sons des menus
channel-a = Canal A
channel-b = Canal B
channel-c = Canal C
background = Dans une autre fenêtre
background-continue = Continuer
background-lower = Baisser
background-stop = Silence

turbo-speed = Vitesse du turbo
dead-zone = Zone morte du stick
vibration = Vibration
run-ahead = Images en avance
opposites = Directions opposées

language = Langue
times = Durée des étapes
stage-input = Commandes
stage-machine = Machine
stage-drawing = Dessin
stage-display = Affichage
language-en = English
language-fr = Français
bios-open = BIOS libre de Cartshard
bios-choose = Choisir un fichier BIOS
bios-help = Le BIOS libre suffit pour les jeux. Ton propre fichier sert au prochain démarrage d'un jeu.
saves-choose = Choisir le dossier des sauvegardes
saves-folder = Sauvegardes : { $path }
saves-moved =
    { $count ->
        [one] Les sauvegardes sont maintenant dans ce dossier. { $count } a été copiée, et rien n'a été effacé.
       *[other] Les sauvegardes sont maintenant dans ce dossier. { $count } ont été copiées, et rien n'a été effacé.
    }
saves-missing = le dossier des sauvegardes n'est pas là : { $path }
saves-wrong-name = Le nom de ce dossier ne peut pas être gardé dans les réglages.
backup-make = Tout sauvegarder
backup-restore = Tout restaurer
backup-help = Un fichier avec tes sauvegardes, fiches, triches, thèmes et réglages. Les préréglages et enregistrements y sont aussi, mais aucun jeu. Quitte d'abord le jeu. Restaurer commence par garder une copie des fichiers remplacés.
backup-restored = La sauvegarde complète est restaurée. Ce qu'il y avait avant est dans { $path }
backup-wrong = ce fichier n'est pas une sauvegarde complète de Cartshard, ou il est abîmé
report = Rapport de problème
report-help = Lis ce texte avant de le partager. Il a les versions, les réglages, les erreurs et l'empreinte du dernier jeu. Il ne contient ni jeu, ni sauvegarde, ni image. Rien n'est envoyé : Cartshard fait seulement un fichier.
report-save = Enregistrer dans un fichier
folder-use = Utiliser ce dossier
data-folder = Images, enregistrements et fiches : { $path }

## What each option does, shown when it is selected

resume-help = Que faire quand tu avais quitté ce jeu en cours de partie.
skip-start-up-help = Le jeu démarre tout de suite, sans l'écran de la console.
auto-pause-help = Met en pause si tu changes de fenêtre ou débranches la manette.
auto-save-help = Sauvegarde toute seule pendant le jeu. 0 la désactive.
rewind-length-help = Jusqu'où tu peux revenir. 0 désactive le rembobinage.
fast-speed-help = Vitesse du jeu pendant l'avance rapide.
slow-speed-help = Vitesse du jeu pendant le ralenti.
picture-mode-help = LCD garde les pixels d'origine. HD lisse les contours.
full-screen-help = L'image couvre tout l'écran.
monitor-help = L'écran utilisé en plein écran. 0 est celui de la fenêtre.
picture-size-help = Pixels exacts : le plus net. Toute la hauteur : le plus grand.
bezel-help = Ce qui est dessiné autour du jeu.
wait-for-screen-help = Ne montre jamais deux moitiés d'images différentes.
smooth-help = Le jeu suit ton écran. Sa vitesse change de 0,5 % au plus.
dark-help = Une image noire entre les autres. Demande 120 Hz ou plus.
brightness-help = Rend toute l'image plus claire ou plus sombre.
contrast-help = Éloigne ou rapproche le clair et le sombre.
saturation-help = Rend les couleurs plus vives ou plus douces.
gamma-help = Change les teintes du milieu, pas le noir ni le blanc.
warmth-help = Plus orange, ou plus bleu.
flat-shades-help = En HD, les trames de points deviennent une teinte unie.
grid-help = En LCD, de fines lignes entre les pixels.
grid-hd-help = En HD, de fines lignes entre les pixels.
ghosting-help = En LCD, ce qui bouge laisse une trace, comme sur la console.
ghosting-hd-help = En HD, ce qui bouge laisse une trace, comme sur la console.
shadow-help = Une ombre douce sous les pixels sombres.
flicker-help = Les objets qui clignotent restent visibles.
scanlines-help = Des lignes sombres, comme sur une vieille télévision.
glow-help = Les parties claires brillent autour d'elles.
curve-help = Une image arrondie, comme sur une vieille télévision.
sound-mode-help = Original : le son de la console. Propre : plus doux. HD : plus riche.
hd-strength-help = À quel point le mode HD change le son.
room-help = En HD, à quel point le son remplit une pièce.
bass-help = Les sons graves, plus forts ou moins forts.
treble-help = Les sons aigus, plus forts ou moins forts.
width-help = 0 % donne le même son dans les deux oreilles.
night-help = Les sons forts baissent, et les faibles montent.
volume-help = Le jeu et les sons des menus.
mute-help = Plus aucun son.
menu-sounds-help = De petits sons quand tu te déplaces et choisis dans les menus.
channel-a-help = La première voix de la puce sonore.
channel-b-help = La deuxième voix de la puce sonore.
channel-c-help = La troisième voix de la puce sonore.
background-help = Le son du jeu pendant que tu utilises une autre fenêtre.
turbo-speed-help = Nombre d'appuis par seconde d'un bouton turbo.
dead-zone-help = De combien le stick doit bouger avant de compter.
vibration-help = La manette vibre sur les bruits forts.
run-ahead-help = Cache le retard d'un jeu. Prends le plus petit nombre qui marche.
opposites-help = Gauche et droite, ou haut et bas, peuvent aller ensemble.
menu-colours-help = Beige, ou vert sombre.
text-size-help = La taille de tout ce qui est dans les menus.
high-contrast-help = Des menus en noir, blanc et jaune.
less-motion-help = Rien ne bouge tout seul dans les menus.
flashes-help = Les sauts de lumière arrivent doucement. Des flashs peuvent rester.
times-help = Montre sur le jeu la durée de chaque étape d'une image.
language-help = La langue des menus.

## The commands, shown when a game starts

reminder = Commandes
reminder-move = Se déplacer

## Assignments

assign = Touches et boutons
keyboard = Clavier et souris
any-pad = Toutes les manettes
side-up = Haut
side-down = Bas
side-left = Gauche
side-right = Droite
stick = Stick : { $side }
stick-press-left = Stick gauche
stick-press-right = Stick droit
pad-cross = Croix
pad-circle = Rond
pad-square = Carré
pad-triangle = Triangle
combine = Une touche garde ses autres actions
layouts = Dispositions prêtes :
layout-usual = Habituelle
layout-left = Main gauche
layout-right = Main droite
press-once = Un appui
press-once-help = Un appui : l'action reste active jusqu'à l'appui suivant, au lieu d'être maintenue.
press-now = { $action } : appuie maintenant sur une touche ou un bouton. Échap annule.
turbo = Turbo { $button }
do-menu = Menu
do-pause = Pause et reprise
do-rewind = Rembobiner (maintenu)
do-fast-forward = Avance rapide (maintenue)
do-fast-forward-switch = Avance rapide (marche ou arrêt)
do-slow-motion = Ralenti (marche ou arrêt)
do-next-frame = Image suivante
do-save = Sauvegarder
do-load = Charger
do-next-slot = Emplacement suivant
do-previous-slot = Emplacement précédent
do-undo = Annuler charger ou sauvegarder
do-restart = Redémarrer le jeu
do-screenshot = Capture d'écran
do-full-screen = Plein écran
do-louder = Plus fort
do-quieter = Moins fort
do-mute = Muet

## Themes

copy = Copier
change = Modifier
delete = Supprimer
cancel = Annuler
shade-1 = Clair
shade-2 = Moyen clair
shade-3 = Moyen foncé
shade-4 = Foncé
close-shades = Deux teintes sont difficiles à distinguer.
share-themes = Pour partager un thème, envoie son fichier depuis ce dossier. Pour en ajouter un, dépose son fichier sur cette fenêtre.
presets = Mes préréglages
preset-save = Garder ce rendu
preset-added = Préréglage ajouté : { $name }
share-presets = Un préréglage garde les thèmes, les filtres et les couleurs. Pour en partager un, envoie son fichier depuis ce dossier. Pour en ajouter un, dépose son fichier sur cette fenêtre.
retroarch-choose = Choisir un filtre RetroArch
retroarch-none = Aucun filtre RetroArch
retroarch-used = Filtre RetroArch : { $name }
retroarch-help = Un fichier .slangp, fait pour RetroArch. Il remplace la grille, l'ombre et les effets de télévision. Il contient du code pour la carte graphique. Ne choisis qu'un fichier de confiance.
retroarch-refused = Ce filtre RetroArch ne peut pas être utilisé : { $text }
theme-new = Mon thème
theme-one-colour = Quatre teintes de cette couleur
theme-codes = Utiliser ces codes
palette-open = Ouvrir une palette (.hex ou .gpl)
palette-wrong = Aucune couleur trouvée. Une couleur s'écrit ainsi : #F0785F.

## Triches

cheats = Triches
cheats-none = Aucune triche pour l'instant. La recherche ci-dessous aide à en trouver une.
cheats-on = Triches actives : { $count }
cheat-imported = importée
cheat-share = Exporter
cheat-value = Valeur à garder
cheat-add = Garder cette triche
cheats-import = Importer des triches
cheats-import-help = Ces triches sont pour ce jeu. Elles restent désactivées jusqu'à ce que tu les actives, et ne remplacent aucune des tiennes. Rien ne prouve qu'elles fonctionnent.
cheats-accept = Ajouter ces triches
cheats-export = Exporter les triches choisies
cheats-need-game = Ouvre d'abord le jeu, puis ajoute ses triches.
cheats-other-game = Ces triches sont pour un autre jeu, ou pour une autre version.
cheats-wrong-file = Ce fichier ne contient pas de triches de Cartshard.
finder = Trouver un nombre
finder-help = Commence, puis joue jusqu'à ce que le nombre change. Reviens et dis ce qui s'est passé. Recommence jusqu'à ce qu'il reste peu d'endroits.
finder-start = Commencer une recherche
finder-again = Recommencer
finder-left = Endroits restants : { $count }
finder-lower = Il est plus petit
finder-higher = Il est plus grand
finder-same = Il est pareil
finder-changed = Il a changé
finder-exact = C'est ce nombre
finder-use = Utiliser celui-ci
