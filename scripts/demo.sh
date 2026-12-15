#!/usr/bin/env sh
# Rejoue la suite de tests puis le match de démonstration (MVP, point 4).
set -e
cd "$(dirname "$0")/.."

echo "== Tests =="
cargo test --workspace --quiet

echo
echo "== Assemblage des agents =="
mkdir -p target/agents
cargo run --quiet -p palestre -- asm agents/idler.asm -o target/agents/idler.pbc
cargo run --quiet -p palestre -- asm agents/recolteur.asm -o target/agents/recolteur.pbc

echo
echo "== Match : recolteur (A) contre idler (B) =="
cargo run --quiet -p palestre -- match target/agents/recolteur.pbc target/agents/idler.pbc
