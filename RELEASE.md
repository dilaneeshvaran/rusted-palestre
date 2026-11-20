# verification de livraison

responsable : Dilan ; relecteur : Yussef
carte : DIL-07, du 2026-12-07 au 2027-01-05 a 18:00 Europe/Paris
reference : SPEC-PBC-v1.md, version 1.8.0, annexes A, B, D, E et K

## checklist d'acceptation

- [x] procedure locale et fiche de divergence preparees
- [x] revision actuelle verifiee sur une extraction propre des fichiers suivis
- [x] tests locaux du serveur, du client et des commandes passes
- [ ] echanges croises avec une implementation externe et compte rendu de la seance
- [ ] divergences reproduites corrigees avec tests de regression et journal si decision technique
- [ ] fonctionnalites prevues et corrections d'acceptation terminees avant le 18 decembre
- [x] match local, deux programmes .pbc de demonstration et commande de replay verifies
- [x] tests de proprietes et fuzzing executes, resultats conserves
- [x] documentation des modules et des commandes, slides et contenu du rendu verifies
- [ ] dix entrees de journal minimum relues, statuts et comprehension renseignes honnetement
- [ ] trois cas d'adoption sans comprehension initiale totale documentes comme demandes par le sujet, sans inventer de temoignage
- [ ] revision integree controlee depuis un clone propre le 5 janvier
- [ ] aucun probleme bloquant ouvert, revue de Yussef et revision finale consignees
- [ ] contenu remis et preuve du depot conserves avant le 6 janvier 2027 a 09:00 Europe/Paris

la date de la seance d'interoperabilite en decembre reste a confirmer
les controles du 20 octobre sont une preparation ; le gel reste a verifier le 5 janvier

## controles depuis un clone propre

depuis le depot integre, choisir le commit a livrer et un dossier de controle inexistant
exemple PowerShell, sans reutiliser le dossier de compilation habituel :

    $releaseRevision = git rev-parse HEAD
    git clone --no-hardlinks --no-checkout . ../palestre-release-check
    Set-Location ../palestre-release-check
    git checkout --detach $releaseRevision
    git status --porcelain
    rustc --version
    cargo --version
    cargo fmt --all -- --check
    cargo clippy --locked --all-targets -- -D warnings
    cargo test --locked
    cargo build --locked

executer les commandes une par une et arreter au premier code de sortie non nul
git status doit etre vide avant les controles et apres, hors fichiers ignores de compilation
conserver les sorties, les codes de sortie, le systeme et le hash complet du commit
pour la soutenance hors ligne, preparer le cache Cargo puis reprendre les commandes Cargo avec --offline, sauf fmt
un cache manquant doit etre prepare avant de conclure au fonctionnement hors ligne

### couverture locale du reseau

pour isoler les controles reseau :

    cargo test --locked --test net_frame --test net_server --test net_client --test cli

| exigence | preuve existante |
|----------|------------------|
| cadrage big-endian, fragmentation, troncature, limites avant allocation | tests/net_frame.rs |
| OPEN, sessions opaques, SHA-256, EXEC repetes, memoires independantes | tests/net_server.rs |
| huit erreurs K.8, maintien de connexion pour deux erreurs seulement | tests/net_server.rs |
| ordre SENSE/ACT/RAND, reponses completes, fautes et coupures sans RESULT | tests/net_server.rs |
| rejeu des octets du transcript et de RESULT, grands resultats | tests/net_server.rs et tests/net_client.rs |
| validation READY/SESSION/RESULT et environnement fourni par le client | tests/net_client.rs |
| vrais processus, plusieurs clients, IPv4 et IPv6, rapport local identique | tests/cli.rs |

ces tests utilisent notre implementation et des pairs scripts ; les echanges externes restent a executer

### verification manuelle des commandes

apres build, generer un petit fichier de controle, sans le compter comme demonstration de match :

    [byte[]]$releaseBytes = @(
        0x50, 0x42, 0x43, 0x31, 1, 0, 0, 0, 0, 0, 0, 14,
        0x60, 2, 0xF0, 0x70, 0xF0, 0x02, 0, 0, 0x61, 0, 0xF0, 0x70, 0xF0, 0
    )
    [IO.File]::WriteAllBytes((Join-Path (Get-Location) 'target/acceptance-callbacks.pbc'), $releaseBytes)
    cargo run --locked -- --help
    cargo run --locked -- --version
    cargo run --locked -- run target/acceptance-callbacks.pbc

le programme lit l'energie, demande RAND, tente MOVE nord puis demande RAND a nouveau
il trace les quatre reponses, avec gaz 35, fault: null, act: MOVE arg=0 ok=false et memoire nulle
run utilise une case vide et une graine fixe, budget 1000

dans un premier terminal, depuis la racine de la copie :

    cargo run --locked -- exec --listen 127.0.0.1:9000

attendre listening on 127.0.0.1:9000, puis dans un second terminal au meme endroit :

    cargo run --locked -- run target/acceptance-callbacks.pbc > target/acceptance-local.txt
    cargo run --locked -- client 127.0.0.1:9000 target/acceptance-callbacks.pbc > target/acceptance-remote.txt
    Compare-Object (Get-Content target/acceptance-local.txt) (Get-Content target/acceptance-remote.txt)

les deux executions doivent sortir avec le code 0, Compare-Object ne doit rien afficher
la trace attendue est [1, 6364136223846793006, 0, -4561710125552423657]
arreter le serveur avec Ctrl+C ; refaire avec [::1]:9000 cote serveur et client
en cas de port occupe, choisir le meme autre port des deux cotes

## seance d'interoperabilite

1. noter les revisions des deux groupes et les versions READY, comparer seulement les versions majeure et mineure identiques
2. executer notre client contre leur serveur, puis leur client contre notre serveur
3. echanger les programmes de controle prepares par Yussef : gaz, sauts dans un operande, decalages et fautes
4. fixer les 256 cellules, le budget et chaque reponse SENSED/ACTED/DREW ; comparer callbacks, gaz, faute, action, trace et memoire
5. rejouer les memes entrees deux fois ; conserver les trames et le RESULT bruts pour la reproductibilite de chaque serveur
6. pour chaque ecart, remplir la fiche ci-dessous, ajouter un test qui le reproduit puis corriger le module concerne

la commande client actuelle fournit uniquement l'environnement isole de run, avec un tour et un budget de 1000
pour un autre budget ou des reponses imposees, utiliser execute_remote avec un Environment de test ou le client de controle de la seance
comparer les messages JSON champ par champ entre groupes ; conserver aussi les octets pour localiser les differences de representation
les identifiants SESSION restent opaques et propres a chaque connexion

### fiche de divergence a copier

- identifiant, date, groupe et responsable : a renseigner
- revisions client/serveur et versions READY : a renseigner
- commande, fichier .pbc et SHA-256 du fichier complet : a renseigner
- memoire initiale, budget et reponses aux callbacks dans l'ordre : a joindre
- attendu selon la spec, observe, premiere trame ou instruction differente : a renseigner
- reproduction minimale, test ajoute, revision du correctif et resultat apres correction : a renseigner
- impact bloquant ou non, relecteur et statut ouvert/corrige/reteste : a renseigner

aucune divergence externe enregistree a ce jour ; aucun echange externe effectue

## compte rendu du 20 octobre 2026

- revision controlee : cfef987934440500d575034be5a0c11a3db22b13
- methode : git archive de cette revision, extraction dans un dossier neuf, compilation dans son propre target
- environnement : Windows, rustc 1.98.1, cargo 1.98.1, dependances du cache local
- fmt --all -- --check : code 0
- clippy --locked --offline --all-targets -- -D warnings : code 0
- test --locked --offline : 120 tests passes, aucun echec ni test ignore
- build --locked --offline : code 0
- procedure manuelle ci-dessus : help, version, run et client passes, rapports identiques en IPv4 et IPv6, codes 0
- rapport du fichier de controle : gaz 35, fault: null, act: MOVE arg=0 ok=false, trace [1, 6364136223846793006, 0, -4561710125552423657], memoire nulle
- divergences reproduites par la suite actuelle : aucune
- revue de Yussef : en attente

points ouverts pour la livraison integree : match, deux fichiers de demonstration et replay, proprietes, fuzzing, documentation finale et slides, dix journaux relus, revues techniques et interop externe
la commande match et les fichiers agents/idler.pbc et agents/harvester.pbc sont encore absents
aucun correctif Rust ni nouvelle decision d'architecture pour cette preparation

## compte rendu du 20 novembre 2026

- revision controlee : 07e0d1e5e1fa6d61c51a82be1d761170d476b035 (main)
- methode : copie de travail sur main, pas un clone propre ; seuls des fichiers du journal et de la documentation y etaient modifies, aucun fichier Rust, script ou .pbc
- environnement : Windows, rustc 1.98.1, cargo 1.98.1, dependances du cache local
- fmt --all -- --check : code 0
- clippy --locked --offline --all-targets -- -D warnings : code 0
- test --locked --offline : 228 tests passes, aucun echec ni test ignore
- proprietes : test --test invariants, 10 proprietes proptest passees
- scripts/demo.ps1 et scripts/replay.ps1 : code 0 ; match agents/idler.pbc agents/harvester.pbc : agent 1 gagne avec 14 portees et 9 d'energie
- empreinte du transcript : c0a465bfe4e2f8a05c338334391b0abf00f186334dad7b428bcab507abb8c7a8, identique sur deux executions et a agents/demo-match.sha256
- fuzzing : non relance, cargo-fuzz ne lie pas sous Windows ; resultats conserves dans fuzz/README.md (loader 3 781 954 et decoder 206 859 executions en 300 s, aucune faille), graines rejouees par tests/fuzz_seeds.rs
- documentation : ARCHITECTURE.md decrit les modules de src, README.md, REPRODUCIBILITY.md et scripts/README.md couvrent run, match, exec et client, les quatre commandes de --help
- slides : soutenance/slides.md et soutenance/slides.pdf presents ; git ls-tree -r --name-only de la revision : 159 fichiers, aucun fichier local de travail

restent ouverts : interop externe, relecture du journal, controle depuis un clone propre le 5 janvier et remise

## gel du 5 janvier et remise

le 5 janvier, reprendre tous les controles depuis un clone propre de la revision integree et executer le vrai replay du match
verifier les commandes documentees contre --help, les fichiers .pbc, le contenu du rendu et le fonctionnement hors ligne
relire les dix journaux minimum avec leur historique, les revues et la liste des divergences ; aucun blocage ne doit rester ouvert

completer ce record avant le gel a 18:00 Europe/Paris :

| champ | valeur finale |
|-------|---------------|
| date et heure Europe/Paris, systeme, versions Rust/Cargo | a renseigner le 5 janvier |
| commit integre controle, hash complet | a renseigner |
| fmt, clippy, tests, build, sorties et codes | a joindre |
| commandes CLI, match, demo, proprietes et fuzzing | resultats a joindre |
| divergences restantes et revue de Yussef | a renseigner |
| fichiers remis, emplacement du depot et empreinte de l'archive si demandee | a renseigner |
| date de remise et preuve de reception avant le 6 janvier a 09:00 | a renseigner |

utiliser git ls-tree -r --name-only <revision> pour verifier les fichiers effectivement livres
si une archive source est demandee, git archive --format=zip --output=../palestre-final.zip <revision> exporte uniquement cette revision
un ajout documentaire final doit identifier clairement le commit de code teste ; tout changement de code impose de reprendre les controles
le lieu et le format de depot doivent etre confirmes selon les consignes du cours avant la remise
