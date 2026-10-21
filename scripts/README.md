# scripts de demonstration et de rejeu

les scripts se placent eux-memes a la racine du depot : aucun chemin propre a une machine, ils marchent depuis n'importe quel dossier
chaque commande qui echoue arrete le script avec un message sur stderr et un code de sortie 1

| script                     | role                                                                       |
|----------------------------|----------------------------------------------------------------------------|
| demo.sh, demo.ps1          | cargo test, cargo build, puis le match idler contre harvester               |
| replay.sh, replay.ps1      | joue le match deux fois et compare les empreintes du transcript            |

## demo

    bash scripts/demo.sh
    powershell -ExecutionPolicy Bypass -File scripts/demo.ps1

le match affiche les reglages fixes, la carte, une ligne par tour d'agent, l'etat final et le gagnant
resultat attendu : end: turn 40, puis winner: agent 1, le harvester porte 14 ressources et garde 9 d'energie

## replay

    bash scripts/replay.sh
    powershell -ExecutionPolicy Bypass -File scripts/replay.ps1

sans argument, les deux empreintes doivent etre egales entre elles et a agents/demo-match.sha256
avec deux fichiers, seules les deux executions sont comparees :

    bash scripts/replay.sh agents/harvester.pbc agents/idler.pbc
    powershell -ExecutionPolicy Bypass -File scripts/replay.ps1 -First agents/harvester.pbc -Second agents/idler.pbc

l'empreinte couvre toute la sortie sauf la premiere ligne, qui contient les chemins des fichiers
si le match ou les agents changent volontairement, regenerer l'empreinte puis la verifier avec replay :

    cargo run --locked --quiet -- match agents/idler.pbc agents/harvester.pbc | tail -n 1 | sed 's/^transcript sha256: //' > agents/demo-match.sha256

## exemple client / serveur en local

dans un premier terminal, depuis la racine du depot :

    cargo run --locked -- exec --listen 127.0.0.1:9000

attendre listening on 127.0.0.1:9000, puis dans un second terminal :

    cargo run --locked -- client 127.0.0.1:9000 agents/harvester.pbc
    cargo run --locked -- run agents/harvester.pbc

les deux rapports doivent etre identiques : gas_used: 149, fault: null, act: null, trace: []
le serveur execute le programme et demande chaque SENSE au client, qui repond avec le meme environnement isole que run
arreter le serveur avec Ctrl+C ; meme exemple en IPv6 avec [::1]:9000, ou un autre port libre des deux cotes

## verification depuis un clone propre

    git clone https://github.com/dilaneeshvaran/rusted-palestre.git palestre-check
    cd palestre-check
    bash scripts/demo.sh
    bash scripts/replay.sh
