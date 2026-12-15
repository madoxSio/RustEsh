# D-006 — Le lien avec le monde : un trait `World`

| Champ    | Valeur                         |
|----------|--------------------------------|
| ID       | D-006                          |
| Date     | 2026-12-15                     |
| Auteurs  | Mahamadou                      |
| Statut   | adoptée                        |
| Commits  | `3e34286`, `885d557`, `bda3d11` |

## 1. Contexte

Trois instructions ne peuvent pas être calculées par la machine seule : `SENSE k` (lire un capteur),
`ACT k` (tenter une action) et `RAND` (tirer un nombre). La réponse dépend du jeu : la position de
l'agent, les ressources, les murs. Or la même machine doit servir à **deux endroits** :

- le **match local** (MVP), où le monde est notre arène ;
- le **serveur réseau** (annexe K), où ces questions sont transmises au client distant.

La spec impose aussi : une seule action par tour (`AlreadyActed` sinon, **sans** appeler le monde),
`BadAction` pour un `k` hors de `0..=3`, et une machine déterministe (le hasard vient de l'extérieur).

## 2. Options envisagées

### Option A — Mettre la grille dans la machine

- Avantages : tout est au même endroit.
- Inconvénients : la crate `vm` dépendrait des règles du jeu, et le serveur réseau ne pourrait pas
  la réutiliser : il faudrait une deuxième machine, ou des `if` partout.

### Option B — Un trait `World` passé à `run()`

Le trait décrit les trois questions : `sense(k) -> Option<i64>`, `act(action, arg) -> bool` et
`rand() -> i64`. La machine reçoit « quelque chose qui implémente `World` » (`&mut impl World`),
comme un paramètre typé par une interface en Java.

- Avantages : la machine ne connaît pas le jeu. L'arène et le serveur implémentent chacun le trait.
  Pour les tests, un monde vide (`NoWorld`) ou un faux monde suffit.
- Inconvénients : il faut passer le monde à `step()` et `run()`, donc modifier les appels existants.

### Option C — Une liste de réponses fournie d'avance

- Inconvénients : impossible, car la réponse d'un capteur dépend des actions faites juste avant
  dans le même tour.

## 3. Ce que l'assistant IA a proposé

L'assistant a proposé l'option B, avec un fichier `world.rs` dans la crate `vm` qui contient le
trait, un `enum Action { Move, Take, Drop, Eat }`, un `ActRecord` qui retient l'action tentée
(elle fait partie du résultat du tour) et `NoWorld` pour les tests. Il a proposé cet ordre pour
`ACT` : dépiler l'argument, puis `BadAction`, puis `AlreadyActed`, puis seulement l'appel au monde,
et enfin empiler 1 ou 0. Il a aussi proposé de supprimer les branches `_ =>` temporaires de `step()`
et `gas_cost()` puisque les 43 instructions étaient écrites, pour que le compilateur signale tout
oubli.

Pour `TRACE`, il a proposé un `Vec<i64>` réservé une seule fois avec une capacité égale au budget
de gaz : `TRACE` coûte 1, donc un tour ne peut pas en faire plus, et ajouter une valeur ne réalloue
jamais pendant le tour.

Enfin, pour que la mémoire de l'agent survive d'un tour à l'autre, il a ajouté
`Machine::with_memory`, `new` restant un raccourci avec une mémoire à zéro.

Ce que j'ai vérifié : 45 tests dans `vm`. Les cas 032 et 060 du corpus donnent le même gaz
consommé que les fichiers attendus. Le programme « carrés » de la spec donne la trace `[9, 144]`.

## 4. Ce que nous avons décidé, et pourquoi

Option B. C'est le seul choix qui garde **une seule machine** pour le match et pour le réseau, ce
que demande le sujet. Le hasard passe aussi par le monde, ce qui garde la machine déterministe :
même programme, même monde, même résultat.

Pour l'expliquer simplement : la machine est un pilote de drone dans une pièce sans fenêtre, avec un
talkie-walkie. Elle calcule, mais ne voit rien. `SENSE` et `ACT` sont les messages radio, et le
`World` est la personne dehors qui connaît le terrain.

## 5. Ce qui nous ferait changer d'avis

- Si la spec v2 ajoutait des instructions qui parlent au monde : il faudrait ajouter des méthodes au
  trait, et toutes les implémentations devraient suivre.
- Si le serveur réseau avait besoin de `async` : c'est interdit dans le moteur, donc l'appel réseau
  devra rester bloquant derrière le trait.

## Historique

- 2026-12-15 : création, après `SENSE`, `ACT`, `RAND` et `TRACE`.
