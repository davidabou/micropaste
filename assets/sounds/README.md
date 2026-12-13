# Bruitages du companion (style Doux)

WAV mono, 48 kHz, 16 bits. Les volumes relatifs sont ceux du prototype : joue tous les fichiers au même gain et règle le volume global dans l'app. Le son le plus fort (`star.wav`) est à −1 dBFS.

Dans le prototype, chaque son varie de ±2,5 % de hauteur à chaque lecture. Pour reproduire ça, change la vitesse de lecture d'un facteur aléatoire entre 0,975 et 1,025.

Les instants sont comptés en millisecondes depuis le début de l'action, à vitesse 1×.

| Action | Fichier | Quand |
|---|---|---|
| Survol | `hover.wav` | Le curseur entre sur le companion (mode compact, au repos) |
| Appui | `press.wav` | Bouton de souris enfoncé |
| Ouverture du menu | `open.wav` | Au relâchement, quand le morph démarre |
| Fermeture | `close.wav` | Début de la fermeture |
| Copie | `copy.wav` | La goutte s'écrase (≈ 435 ms) ; le second clic, 60 ms plus tard, la fait éclater en deux yeux |
| Copie, menu ouvert | `copy.wav` | La nouvelle ligne s'insère |
| Coller | `chime.wav` | Le saut vers l'app, avec la bulle « Pasted » |
| Prise en main | `pop.wav` | Il est attrapé pour être déplacé |
| Pose | `land.wav` | Il est reposé après un déplacement |
| Favori | `merge.wav` | Les yeux foncent l'un vers l'autre (≈ 130 ms) |
| | `star.wav` | L'étoile apparaît (≈ 300 ms) |
| | `twinkle.wav` | À chaque pulsation : +440 ms puis +420 ms après `star` |
| | `split.wav` | L'étoile se sépare en deux yeux |
| Doublon | `no.wav` | Début du mouvement de tête (≈ 130 ms) |
| Donnée sensible | `shh.wav` | Les yeux se ferment |
| | `tink.wav` | 1,3 s plus tard, quand il rouvre un œil |
| Réveil | `wake.wav` | Début du réveil |

Les clignements d'yeux et l'endormissement sont volontairement silencieux.

`open`, `close`, `copy` et `chime` sont rendus d'après les recettes Web Audio de [starc007/ui-components](https://github.com/starc007/ui-components/tree/main/lib/sounds) (`open.ts`, `close.ts`, `copy.ts`, `chime.ts`), avec une touche plus organique : bruit rose pour les souffles, attaques plus douces, partiels doublés qui battent un peu, timing et niveaux légèrement humanisés, aigus adoucis et une pièce un peu plus grande.
