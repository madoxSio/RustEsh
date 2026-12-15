# D-007 — Un assembleur texte vers `.pbc`

| Champ    | Valeur     |
|----------|------------|
| ID       | D-007      |
| Date     | 2026-12-15 |
| Auteurs  | Mahamadou  |
| Statut   | adoptée    |
| Commits  | `20386d1`  |

## 1. Contexte

Pour le match du MVP, il faut écrire au moins deux agents. Écrire un `.pbc` à la main, octet par
octet (`02 00 03 60 02 …`), est illisible, et une seule erreur casse le programme. Le plus dur est
de compter les octets à la main pour chaque saut. Le sujet cite d'ailleurs un assembleur parmi les
bonus possibles.

## 2. Options envisagées

### Option A — Écrire les octets à la main dans les tests

- Avantages : rien à coder.
- Inconvénients : illisible, et chaque modification d'un agent oblige à recalculer tous les sauts.

### Option B — Un assembleur en une seule passe

- Inconvénients : un saut vers une étiquette écrite **plus bas** est impossible, car on ne connaît
  pas encore son adresse.

### Option C — Un assembleur en deux passes

La passe 1 parcourt tout le texte sans rien écrire et note l'adresse de chaque étiquette dans une
`HashMap`. La passe 2 écrit les octets ; pour un saut, elle cherche l'étiquette et calcule la
distance avec la règle B.4 (cible moins l'adresse de l'instruction suivante).

- Avantages : on peut sauter vers le haut comme vers le bas.
- Inconvénients : un peu plus de code.

## 3. Ce que l'assistant IA a proposé

L'assistant a proposé l'option C, dans un fichier `asm.rs` de la crate `pbc`, puisque cette crate
connaît déjà le format du fichier. Il a proposé :

- un dictionnaire `mnemonic` (un grand `match`) qui donne, pour chaque mot, l'opcode et le type
  d'opérande (`None`, `U8`, `U16`, `I16`, `Jump`) ;
- les commentaires après `;`, les nombres décimaux ou hexadécimaux, et une directive `.const` pour
  remplir la table des constantes ;
- une erreur `AsmError { line, message }` qui donne toujours le numéro de ligne, sans aucun `panic` ;
- `build_file`, qui écrit l'en-tête `PBC1`, la version, les drapeaux, les constantes et le code,
  c'est-à-dire l'inverse exact de notre chargeur.

Ce que j'ai vérifié : le programme « carrés » de la spec, écrit en texte, donne exactement les 19
octets du fichier officiel du corpus. Les erreurs (instruction inconnue, nombre trop grand,
étiquette absente) donnent un message avec la ligne. 25 tests passent dans `pbc`.

## Ce qui n'a pas marché

Au début, je confondais les deux tables : je pensais que `SENSE 2` était rangé dans la `HashMap`
avec la clé `SENSE` et la valeur 2. En fait, le dictionnaire traduit les mots, et les octets sont
simplement **ajoutés à la suite** dans une liste (`Vec<u8>`). La `HashMap` ne sert qu'aux
étiquettes, donc qu'aux sauts.

## 4. Ce que nous avons décidé, et pourquoi

Option C. Les agents du match (`agents/idler.asm`, `agents/recolteur.asm`) sont maintenant lisibles
et modifiables, et la commande `palestre` accepte directement un fichier `.asm`. Je peux expliquer
le principe en trois phrases : un dictionnaire traduit chaque mot en opcode ; deux passes, la
première note les étiquettes, la seconde écrit les octets ; chaque erreur donne sa ligne.

## 5. Ce qui nous ferait changer d'avis

- Si la spec v2 changeait la taille ou le format d'une instruction : il faudrait mettre à jour le
  dictionnaire, et le test sur le programme « carrés » le signalerait.
- Si on écrivait un désassembleur (bonus) : on ajouterait un test « assembler(désassembler(p)) == p »
  pour vérifier les deux en même temps.

## Historique

- 2026-12-15 : création, avec l'assembleur.
