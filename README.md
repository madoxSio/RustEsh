# RustEsh — machine PBC (projet Palestre)

Machine virtuelle déterministe pour le bytecode PBC (spec `SPEC-PBC-v1.md` v1.9.0), avec un
assembleur et une arène locale pour faire jouer deux agents.

## Rejouer la démonstration (tests + match)

```sh
./scripts/demo.sh
```

## Commandes

```sh
cargo run -p palestre -- asm agents/recolteur.asm -o recolteur.pbc   # texte → .pbc
cargo run -p palestre -- run recolteur.pbc                            # exécution seule, sans monde
cargo run -p palestre -- match agents/recolteur.asm agents/idler.asm  # match local (--show, --seed, --turns)
```

## Organisation

| Crate | Rôle |
|---|---|
| `pbc` | format `.pbc` : chargeur, décodeur, fautes, assembleur |
| `vm` | la machine : pile, mémoire, gaz, 43 instructions, trait `World` |
| `arena` | le jeu : plateau, tours, actions, capteurs, vainqueur |
| `exec` | serveur réseau (annexe K), à venir |
| `palestre` | la commande |

Les décisions de conception sont dans `journal/`.

## Avant chaque commit

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
