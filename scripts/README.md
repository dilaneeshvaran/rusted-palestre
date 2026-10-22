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

run et client acceptent aussi --repeat N et --transcript :

    cargo run --locked -- client 127.0.0.1:9000 agents/harvester.pbc --repeat 3 --transcript
    cargo run --locked -- run agents/harvester.pbc --repeat 3 --transcript

--repeat joue N tours ; le client les envoie comme N EXEC sur la meme session, et chaque tour repart de la memoire du precedent
--transcript ecrit chaque rappel avant le rapport du tour, par exemple callback SENSE 2 -> 1 ou callback ACT MOVE 0 -> false
le client ecrit aussi session <identifiant> sur stderr : stdout reste comparable ligne a ligne avec run
un tour en faute donne le code de sortie 1, apres l'affichage de tous les tours

## interoperabilite avec les autres groupes

notre client contre leur serveur : comparer la sortie distante a run, avec les memes options

    cargo run --locked --quiet -- run agents/harvester.pbc --repeat 3 --transcript > target/local-harvester.txt
    cargo run --locked --quiet -- client <IP:PORT> agents/harvester.pbc --repeat 3 --transcript > target/<groupe>-harvester.txt 2> target/<groupe>-harvester.err

puis diff target/local-harvester.txt target/<groupe>-harvester.txt, ou Compare-Object sous PowerShell
refaire avec agents/idler.pbc et les programmes de controle de la seance ; une sortie identique avec --repeat montre aussi les EXEC repetes
.err donne l'identifiant de session recu : il doit revenir tel quel dans chaque EXEC, meme s'il n'est pas numerique

leur client contre notre serveur : l'ouvrir sur le reseau de la salle, autoriser palestre dans le pare-feu, puis donner l'IP de la machine

    cargo run --locked --release -- exec --listen 0.0.0.0:9000

pour chaque ecart : garder les deux sorties et le .err, remplir la fiche de divergence de RELEASE.md,
ecrire un test qui reproduit l'ecart, puis corriger le client, le chargeur ou l'arithmetique

## materiel verifie pour alade

a remettre a alade avant le 22 decembre : ce fichier, agents/README.md et le commit verifie
derniere verification : 2026-10-22, branche vincent/client-interop sur main 51e796d, Windows 11, rustc 1.98.1

| controle                                                        | resultat                                                  |
|-----------------------------------------------------------------|-----------------------------------------------------------|
| scripts/replay.ps1                                              | replay: ok, empreinte c0a465bf...c7a8                     |
| client et run, idler, --repeat 3 --transcript, serveur local     | sorties identiques, session c1_s1, gas_used: 0            |
| client et run, harvester, --repeat 3 --transcript, serveur local | sorties identiques, session c2_s1, gas_used: 149          |
| cargo test --locked                                             | tous les tests passent, dont client contre notre serveur  |

refaire ces controles depuis un clone propre de main peu avant la remise, puis noter ici la date et le commit
