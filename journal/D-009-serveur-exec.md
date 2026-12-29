# D-009 : Le serveur `palestre exec`

| Champ    | Valeur        |
|----------|---------------|
| ID       | D-009         |
| Date     | 2026-12-29    |
| Auteurs  | Alix          |
| Statut   | adoptée       |
| Commits  | 079d0ce, 833da3d, 5f7b29d, 2acd1f2, 282cb4d, e3d125f|

## 1. Contexte

Notre machine savait exécuter un programme, mais seulement depuis notre projet (`run` et `match`).
Le sujet impose une commande `palestre exec` : un client envoie un programme, une mémoire et un
budget de gaz, et reçoit le résultat, selon le protocole de l'annexe K. C'est ce qui permet au
script du sujet et aux autres groupes de tester notre machine.

Le serveur n'a pas de grille. Quand le programme utilise `SENSE`, `ACT` ou `RAND`, il doit poser
la question au client et attendre sa réponse. Il y avait donc deux choix à faire : la forme des
échanges, et quoi faire si le client part ou répond n'importe quoi pendant une exécution.

## 2. Options envisagées

### Choix 1 : la forme des échanges

**Option A : `--in` / `--out`**, deux fichiers ou tubes nommés, une ligne `NOM JSON` par message.

- Avantages : les messages se lisent à l'œil, on peut écrire une conversation à la main dans un
  fichier texte, et il n'y a pas de réseau à gérer.
- Inconvénients : le mode interactif demande des tubes nommés, donc pas de Windows sans WSL.

**Option B : `--listen`**, réseau TCP et messages binaires.

- Avantages : marche sur tous les systèmes.
- Inconvénients : il faut coder le découpage binaire (type, longueur, contenu), et une
  conversation ne se lit plus directement.

### Choix 2 : le client qui part en pleine exécution

Le trait `World` (D-006) ne permet pas de dire « le client est parti » : `sense` renvoie une valeur
ou rien, `act` renvoie vrai ou faux.

**Option C : modifier `World`** pour que ses méthodes puissent renvoyer une erreur.

- Avantages : l'erreur est visible dans les types et la machine s'arrête tout de suite.
- Inconvénients : il faut modifier la machine, l'arène et leurs tests pour un problème qui ne
  concerne que le serveur.

**Option D : retenir le problème dans `Remote`**, le type qui implémente `World` côté serveur.

- Avantages : ni `vm` ni `arena` ne changent.
- Inconvénients : après un problème, la machine peut continuer un peu avec des réponses par
  défaut. C'est sans danger : le gaz garantit qu'elle s'arrête, et le résultat est jeté.

## 3. Ce que l'assistant IA a proposé

L'assistant (Claude) a proposé les options A et D, et le découpage en trois fichiers :

- `message.rs` : lire et écrire une ligne, traduire l'hexadécimal, les erreurs ;
- `server.rs` : la conversation (`OPEN`, `SUBMIT`, `EXEC`) ;
- `remote.rs` : les questions `SENSE`, `ACT` et `RAND` posées au client.

Il a aussi écrit le code et les tests de `exec`, étape par étape. Je les ai intégrés au projet avec
un commit par étape. Il a signalé que presque tout ce code venait de lui et que je devais être
capable de l'expliquer.

Il a signalé une limite : si le client répond à `SENSE` par une faute, on n'accepte que
`BadSensor`. L'annexe K semble en permettre d'autres, mais c'est la seule que la spec prévoit pour
un capteur inconnu (E.3).

Ce que j'ai vérifié : j'ai lancé sur mon Mac le script du sujet (`scripts/demo-exec.py`, mode
`fifo`) contre notre binaire. Le corpus public donne 65 cas conformes sur 65. En mode `demo`, on
voit le récolteur poser ses questions une par une, puis se déplacer.

De son côté, l'assistant a envoyé 1 500 conversations abîmées au hasard au serveur, sur sa copie du
projet, sans aucun `panic`. Cet essai n'est pas dans le dépôt.

## 4. Ce que nous avons décidé, et pourquoi

**Option A.** Une seule des deux formes est exigée et elles sont équivalentes pour la notation. Je
travaille sur Mac, où les tubes nommés marchent, et des messages lisibles sont plus simples à
déboguer.

**Option D.** La machine reste la même pour le match et pour le serveur, comme décidé en D-006.
`Remote` garde le premier problème dans `failure` et ne pose plus de question ensuite. Quand la
machine s'arrête, `run` regarde `failure` : s'il est rempli, aucun `RESULT` n'est envoyé, comme le
demande K.6.

Autres points à retenir :

- une faute du programme (division par zéro, plus de gaz) n'est pas une erreur du serveur : le
  client reçoit un `RESULT` avec le champ `fault` rempli ;
- une ligne est lue jusqu'à 196 678 octets au maximum (K.2), pour qu'un client ne puisse pas
  remplir la mémoire ;
- `SPEC_VERSION` est passée de `palestre` à `exec`, car le serveur l'annonce dans `READY`. Elle
  n'existe toujours qu'à un seul endroit.

## Ce qui a changé en cours de route

Au début, la lecture, l'envoi et les erreurs étaient dans `server.rs`. Quand `remote.rs` en a eu
besoin aussi, ils ont été déplacés dans `message.rs`, pour que les deux fichiers s'en servent.

## 5. Ce qui nous ferait changer d'avis

- Si un autre groupe ou le jury ne pouvait tester qu'en réseau : on ajouterait `--listen`. `serve`
  accepte n'importe quelle entrée et sortie, mais il faudrait écrire le codage binaire.
- Si la spec v2 ajoutait des questions au client, ou des fautes possibles dans `SENSED` : l'option C
  deviendrait plus intéressante.
- Si un cas caché ou un autre groupe obtenait un échange différent du nôtre.

## Historique

- 2026-12-29 : choix faits et serveur codé. Fiche finalisée le même jour, après le code.