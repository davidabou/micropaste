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
| Copie lourde | `copy.wav` | Plus grave à mesure que le clip est lourd (texte long, nombreux fichiers, grande image), jusqu'à 0,82× |
| Copie d'une image | `press.wav` à 1,35× | L'obturateur : les yeux carrés se ferment d'un coup, 260 ms après l'éclatement |
| Coller | `chime.wav` | Le saut vers l'app, avec la bulle « Pasted » |
| Glisser vers une autre app | `chime.wav` | Le même saut, avec la bulle « Dropped » |
| Lancement | `pop.wav` | Il sort de la barre des tâches (≈ 250 ms) |
| | `wake.wav` | Il ouvre l'œil droit (≈ 1,4 s) |
| | `chime.wav` | Il te sourit (≈ 2,95 s) |
| Prise en main | `pop.wav` | Il est attrapé pour être déplacé |
| Pose | `land.wav` | Il est reposé après un déplacement |
| Lancer | `swipe.wav` | Il est lâché en plein élan |
| | `land.wav` de 1,3× à 0,9× | À chaque rebond, plus grave quand le choc est fort |
| Caresses | `purr.wav` | Dès le quatrième aller du curseur, puis toutes les 800 ms tant que ça dure |
| | `twinkle.wav` | Au quatorzième, quand ses yeux deviennent des cœurs |
| Palier, anniversaire ou nouvel an | `chime.wav` | Le premier saut, avec les confettis et la bulle (≈ 170 ms) |
| | `twinkle.wav` | Le second saut et la seconde volée (≈ 640 ms) |
| Bilan de l'année | `chime.wav` | Premier écran |
| | `select.wav` | Les écrans suivants |
| | `twinkle.wav` | Le clip le plus utilisé, les yeux en cœur |
| | `shh.wav` | Les données sensibles, les yeux fermés |
| | `star.wav` | Le résumé |
| | `collapse.wav` | Retour à la liste |
| Réorganisation | `swipe.wav` | Un clip est lâché à sa nouvelle place dans une collection |
| Favori | `merge.wav` | Les yeux foncent l'un vers l'autre (≈ 130 ms) |
| | `star.wav` | L'étoile apparaît (≈ 300 ms) |
| | `twinkle.wav` | À chaque pulsation : +440 ms puis +420 ms après `star` |
| | `split.wav` | L'étoile se sépare en deux yeux |
| Doublon | `no.wav` | Début du mouvement de tête (≈ 130 ms) |
| Donnée sensible | `shh.wav` | Les yeux se ferment |
| | `tink.wav` | 1,3 s plus tard, quand il rouvre un œil |
| Réveil | `wake.wav` | Début du réveil |
| Dépôt dans une collection | `drop.wav` | Un clip est lâché sur l'onglet d'une collection qui ne l'avait pas, avec le rebond de l'onglet |
| Changement d'onglet | `select.wav` | Un autre onglet (History ou une collection) s'affiche, au clic ou avec Tab. Sans la résonance métallique de `select.ts` : un cran en bois |
| Suppression | `delete.wav` | Un clip est retiré d'un onglet, ou une collection supprimée : les yeux se plissent avec le papier froissé |
| Détails d'un clip | `expand.wav` | La page des détails arrive par-dessus la liste |
| | `collapse.wav` | La page des détails repart, la liste revient |

Les clignements d'yeux, l'endormissement, le plongeon quand une app passe en plein écran et le retour sont volontairement silencieux.

`open`, `close`, `copy`, `chime`, `delete`, `select`, `drop`, `swipe`, `expand` et `collapse` sont rendus d'après les recettes Web Audio de [starc007/ui-components](https://github.com/starc007/ui-components/tree/main/lib/sounds) (`open.ts`, `close.ts`, `copy.ts`, `chime.ts`, `delete.ts`, `select.ts`, `drop.ts`, `swipe.ts`, `expand.ts`, `collapse.ts`), avec une touche plus organique : bruit rose pour les souffles, attaques plus douces, partiels doublés qui battent un peu, timing et niveaux légèrement humanisés, aigus adoucis et une pièce un peu plus grande.
