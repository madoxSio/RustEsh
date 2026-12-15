# D-008 — Le monde de l'arène pour le match du MVP

| Champ    | Valeur                |
|----------|-----------------------|
| ID       | D-008                 |
| Date     | 2026-12-15            |
| Auteurs  | Mahamadou             |
| Statut   | adoptée               |
| Commits  | `81830ac`, `a9118f1`  |

## 1. Contexte

Le MVP demande un match entre deux agents, rejouable par une commande. La spec fixe les règles d'un
tour (annexe E.2), les capteurs (E.3), les actions et le vainqueur (E.5). Elle **ne fixe pas** le
monde : taille de la grille, murs, place des ressources, énergie de départ. Il fallait donc le
choisir nous-mêmes, et que le match soit rejouable à l'identique.

## 2. Options envisagées

### Option A — Un monde généré au hasard

- Inconvénients : deux matchs différents à chaque lancement, sauf à enregistrer la graine ; plus
  difficile à tester et à montrer.

### Option B — Un monde fixe et simple, et un hasard à graine

Une grille 8×8 sans murs, l'agent A au coin nord-ouest et l'agent B au coin sud-est, 100 d'énergie
au départ, et des tas de 10 ressources placés par une formule fixe (`(x*3 + y*5) % 7 == 2`). Le
hasard de `RAND` vient d'un petit générateur `xorshift64` avec une graine (42 par défaut).

- Avantages : même graine, même match ; facile à afficher et à tester.
- Inconvénients : le monde est peu varié, ce qui suffit pour le MVP mais pas pour un vrai tournoi.

## 3. Ce que l'assistant IA a proposé

L'assistant a proposé l'option B, dans une nouvelle crate `arena` :

- `board.rs` : la grille, les agents, et `TurnView`, qui implémente `World` (voir D-006) pour un
  agent pendant son tour ;
- `game.rs` : `Match`, avec `play_turn()` qui suit les étapes E.2, `outcome()` pour le vainqueur
  (le plus de ressources portées, puis le plus d'énergie, sinon égalité) et `play()` ;
- deux agents en assembleur (D-007) : `idler` (ne fait rien) et `recolteur` (mange si son énergie
  est basse, ramasse, va vers une ressource voisine, sinon bouge au hasard) ;
- la commande `palestre match` et le script `scripts/demo.sh`, qui lance les tests puis le match.

Il m'a signalé les choix d'interprétation que la spec laisse ouverts, et que je retiens ici :

- **Faute pendant un tour** : on restaure une copie (`clone`) de tout le plateau, prise avant le
  tour, mémoire de l'agent comprise ; l'agent perd quand même 1 d'énergie.
- **La mémoire** de l'agent est gardée d'un tour à l'autre quand le tour finit sans faute.
- **`TAKE`** ramasse au plus 5 ressources et réussit toujours, même s'il n'y a rien.
- **Le générateur aléatoire** n'est pas dans la copie : un tour fautif consomme quand même ses
  tirages.

Ce que j'ai vérifié : 8 tests dans `arena`, dont « le récolteur bat l'idler », « deux matchs avec
la même graine sont identiques » et « une faute restaure le plateau mais l'énergie baisse ».
`./scripts/demo.sh` donne : fin après 100 tours, agent A avec 19 ressources et 36 d'énergie, agent
B mort, vainqueur agent A.

## Ce qui n'a pas marché

clippy a refusé deux choses au premier essai : la méthode `Rng::next` se confondait avec
`Iterator::next` (renommée `next_value`), et deux `if` imbriqués devaient être fusionnés en un seul
`if … && let Some(…)`.

## 4. Ce que nous avons décidé, et pourquoi

Option B. Elle remplit l'exigence du MVP avec le moins de code possible, et le match est rejouable
à l'identique, ce que le jury pourra vérifier lui-même avec `scripts/demo.sh`.

## 5. Ce qui nous ferait changer d'avis

- Si la spec v2 fixait le monde (taille, murs, ressources) : on remplacerait `Config` et
  `Match::new` par ses valeurs.
- Si un autre groupe interprétait autrement la restauration après faute, ou `TAKE` sans
  ressource : on comparerait nos résultats à J4 et on suivrait la lecture la plus fidèle à la spec.
- Pour un bonus « arène complète » : murs, cartes chargées depuis un fichier, et tournois.

## Historique

- 2026-12-15 : création, avec l'arène et la commande `palestre match`.
