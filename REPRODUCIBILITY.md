# reproduire palestre depuis un clone propre

ce document suffit pour compiler, tester, lancer chaque commande, jouer le match de demonstration et lancer une execution distante
chaque commande a ete lancee telle quelle depuis un clone propre, et chaque sortie montree vient de ce clone ; le releve est a la fin
les commandes se lancent depuis la racine du depot, dans un terminal bash (Linux, macOS ou Git Bash)
cargo s'utilise de la meme facon sous PowerShell ; les variantes PowerShell des scripts et des comparaisons sont dans scripts/README.md et RELEASE.md
l'organisation du code est decrite dans ARCHITECTURE.md

## prerequis

- git
- rust stable avec cargo, rustfmt et clippy ; le releve a ete fait avec rustc 1.98.1
- pour le fuzzing seulement : nightly, cargo-fuzz et Linux ou Docker, voir fuzz/README.md

puis recuperer le depot :

    git clone https://github.com/dilaneeshvaran/rusted-palestre.git
    cd rusted-palestre

## compiler et tester

    cargo build --locked
    cargo test --locked

--locked compile avec les versions de Cargo.lock, sans jamais le modifier
chaque bloc de tests doit finir par test result: ok, sans echec ni test ignore
la ci lance ces quatre controles, a refaire avant d'ouvrir une PR :

    cargo fmt --all -- --check
    cargo clippy --locked --all-targets -- -D warnings
    cargo test --locked
    cargo build --locked

pour une partie seulement :

    cargo test --locked --test arena
    cargo test --locked --lib arena
    cargo test --locked --test net_frame --test net_server --test net_client --test cli
    cargo test --locked --test fuzz_seeds
    cargo test --locked --test invariants
    cargo test --locked --test interop

la premiere joue des matchs en bytecode, la deuxieme lance le module de tests de src/arena.rs (capteurs, actions, tours scriptes, vainqueur),
la troisieme couvre le reseau et les commandes, comme dans RELEASE.md, et la quatrieme rejoue les graines du fuzzing
invariants lance les tests de proprietes proptest des six invariants (tests/YUS-05.md)
interop rejoue le pack de tests/interop contre notre vm et notre serveur, et ecrit son rapport dans target/interop-local.json (tests/interop/README.md)

## les commandes

    cargo run --locked -- --help

| commande | role | code de sortie |
|---|---|---|
| exec --listen ADDR | serveur d'execution distante de l'annexe K | tourne jusqu'a Ctrl+C ; 1 si l'adresse ne peut pas etre ecoutee |
| run FILE [--repeat N] [--transcript] | joue N tours dans une case isolee, graine 1, budget 1000 | 0 ; 1 si un tour finit en faute ou si le fichier est refuse |
| client ADDR FILE [--repeat N] [--transcript] | les memes tours, executes par un serveur exec | comme run, et 1 aussi sur une erreur reseau |
| match FIRST SECOND | match local sur le monde de demonstration | 0 ; 1 si un fichier est refuse |

un argument manquant ou invalide, comme --repeat 0, donne le code 2 avec l'usage de la commande sur stderr
apres cargo build, ./target/debug/palestre <commande> fait la meme chose que cargo run --locked --quiet -- <commande>

### run

    cargo run --locked --quiet -- run agents/harvester.pbc

sortie, code 0 ; la ligne mem donne les 256 cellules, toutes nulles ici :

    environment: one cell, no resources, energy 1, seed 1
    gas_used: 149
    fault: null
    act: null
    trace: []
    mem: [0, 0, 0, 0, 0, 0, 0, 0, ...]

- environment : la case isolee de run, avec une energie de 1, rien de porte, les quatre voisins bloques et la graine 1
- gas_used : le gaz consomme par le tour, sur un budget de 1000
- fault : le nom de la faute, tel que dans l'annexe B.5, ou null
- act : l'action tentee, son argument et sa reponse ok=true ou ok=false, ou null
- trace : les valeurs ecrites par TRACE, dans l'ordre
- mem : la memoire a la fin du tour, celle du debut du tour si le tour finit en faute

harvester voit ses quatre voisins bloques : il finit le tour sans action, apres six SENSE

    cargo run --locked --quiet -- run agents/harvester.pbc --repeat 2 --transcript

--repeat 2 joue deux tours, le second repartant de la memoire du premier ; --transcript ecrit chaque rappel et sa reponse avant le rapport du tour :

    turn 1/2
    callback SENSE 2 -> 1
    callback SENSE 3 -> 0
    callback SENSE 4 -> 0
    callback SENSE 8 -> 15
    callback SENSE 13 -> 0
    callback SENSE 9 -> 0
    environment: one cell, no resources, energy 1, seed 1
    gas_used: 149
    ...
    turn 2/2
    ...

un tour en faute : ce programme de 24 octets ecrit 42 dans mem[0], trace 7, puis tombe sur l'octet 0xFF, qui n'est pas un opcode
target/ existe apres cargo build et n'est pas suivi par git :

    printf 'PBC1\001\000\000\000\000\000\000\014\002\000\052\002\000\000\061\002\000\007\360\377' > target/fault.pbc
    cargo run --locked --quiet -- run target/fault.pbc

sortie, code 1 :

    environment: one cell, no resources, energy 1, seed 1
    gas_used: 9
    fault: BadOpcode
    act: null
    trace: [7]
    mem: [0, 0, 0, 0, 0, 0, 0, 0, ...]

le gaz et la trace restent, l'ecriture de 42 est annulee ; ARCHITECTURE.md explique pourquoi

### match

    cargo run --locked --quiet -- match agents/idler.pbc agents/harvester.pbc

la sortie, dans l'ordre :
1. match: suivi des deux chemins, la seule ligne qui depend de l'endroit du clone
2. setup, walls, resources et starts : les reglages du monde
3. la carte de depart : A et B pour les agents 0 et 1 vivants, # pour un mur, un chiffre pour une ressource (+ au-dessus de 9), . pour une case vide
4. agent 0: sha256 et agent 1: sha256 : l'empreinte de chaque fichier
5. une ligne par tour d'agent : gaz, faute, action et trace, puis la position, l'energie et la charge apres le tour, et dead si l'agent vient de mourir
6. end:, la carte finale, l'etat de chaque agent, puis winner: agent N, ou winner: null (draw) en cas d'egalite
7. transcript sha256: l'empreinte de tout ce qui precede sauf la premiere ligne

extraits du match de demonstration, code 0 :

    turn 1, agent 0: gas 0, fault null, act null, trace [], at (0,0), energy 39, carried 0
    turn 1, agent 1: gas 164, fault null, act MOVE arg=0 ok=true, trace [], at (6,3), energy 38, carried 0
    ...
    turn 40, agent 0: gas 0, fault null, act null, trace [], at (0,0), energy 0, carried 0, dead
    turn 40, agent 1: gas 164, fault null, act MOVE arg=2 ok=true, trace [], at (2,3), energy 9, carried 14
    end: turn 40, 1 agent(s) alive
    ...
    agent 0: dead, at (0,0), energy 0, carried 0
    agent 1: alive, at (2,3), energy 9, carried 14
    winner: agent 1
    transcript sha256: c0a465bfe4e2f8a05c338334391b0abf00f186334dad7b428bcab507abb8c7a8

l'idler meurt au tour 40 et le match s'arrete apres ce tour ; le harvester gagne avec 14 ressources portees
les regles des tours, de la mort et du vainqueur sont celles de l'annexe E

un match nul, avec le meme programme des deux cotes :

    cargo run --locked --quiet -- match agents/idler.pbc agents/idler.pbc

extraits, code 0 :

    turn 40, agent 0: gas 0, fault null, act null, trace [], at (0,0), energy 0, carried 0, dead
    turn 40, agent 1: gas 0, fault null, act null, trace [], at (6,4), energy 0, carried 0, dead
    end: turn 40, 0 agent(s) alive
    ...
    winner: null (draw)

les deux meurent au tour 40 sans rien porter, a energie 0 : ni carried ni energy ne les departage (E.5)
d'autres appariements et leur resultat : tests/interop/arena.md

### exec et client : une execution distante

dans un premier terminal :

    cargo run --locked -- exec --listen 127.0.0.1:9000

attendre la ligne listening on 127.0.0.1:9000 ; le serveur tourne jusqu'a Ctrl+C
dans un second terminal :

    cargo run --locked --quiet -- client 127.0.0.1:9000 agents/harvester.pbc

le serveur execute le programme et envoie chaque rappel au client, qui repond avec la case isolee de run
le rapport est donc celui de run, gas_used: 149 compris
pour le verifier ligne a ligne, sur trois tours et avec les rappels :

    diff <(cargo run --locked --quiet -- run agents/harvester.pbc --repeat 3 --transcript) \
         <(cargo run --locked --quiet -- client 127.0.0.1:9000 agents/harvester.pbc --repeat 3 --transcript)

diff n'affiche rien et sort avec le code 0 ; le client ecrit en plus session suivi de l'identifiant sur stderr, par exemple session c2_s1
les trois tours sont trois EXEC sur la meme session
en IPv6, remplacer 127.0.0.1:9000 par [::1]:9000 des deux cotes
contre le serveur d'un autre groupe, ou pour la seance d'interoperabilite : scripts/README.md et RELEASE.md

## le match de demonstration et son rejeu

### ce qui est fixe

le monde est Setup::demo() dans src/arena.rs, affiche au debut de chaque match :
- grille de 7x5, murs en (3,1), (3,2) et (3,3)
- ressources : 4 en (5,1), 3 en (1,2), 6 en (5,3) et 5 en (1,4)
- agent 0 en (0,0), agent 1 en (6,4), 40 d'energie chacun
- turns_max 500, gas_budget 1000, eat_rate 10, graine 1

les programmes sont agents/idler.pbc et agents/harvester.pbc, versionnes ; le match affiche leur sha256
RAND vient d'un generateur congruentiel lineaire sur 64 bits, en arithmetique enveloppante :

    state = state * 6364136223846793005 + 1
    valeur = state lu comme un i64

- run et client : state part de 1 a chaque commande, donc les deux premiers RAND rendent 6364136223846793006 puis -4561710125552423657
- match : un seul flux pour tout le match, parti de la graine du Setup et tire dans l'ordre des tours ; une faute ne le rembobine pas

rien d'autre ne varie : ni l'heure, ni la machine, ni l'ordre des threads ; un match tourne dans un seul thread, les agents dans l'ordre croissant d'identifiant

### rejouer

    bash scripts/replay.sh

le script joue le match deux fois, compare les deux empreintes, puis les compare a agents/demo-match.sha256 ; resultat attendu, code 0 :

    replay: ok, transcript sha256: c0a465bfe4e2f8a05c338334391b0abf00f186334dad7b428bcab507abb8c7a8

avec deux fichiers, seules les deux executions sont comparees :

    bash scripts/replay.sh agents/harvester.pbc agents/idler.pbc

l'empreinte ne couvre pas la premiere ligne, qui contient les chemins : elle est la meme quel que soit le dossier du clone
la meme verification a la main :

    cargo run --locked --quiet -- match agents/idler.pbc agents/harvester.pbc | tail -n 1
    cat agents/demo-match.sha256

et tout d'un coup, tests compris :

    bash scripts/demo.sh

ce script lance cargo test, cargo build puis le match de demonstration, et finit par demo: ok
si le match ou les agents changent volontairement, regenerer l'empreinte comme le decrit scripts/README.md

## fuzzing

    cargo test --locked --test fuzz_seeds

rejoue toutes les graines de fuzz/seeds sur stable, comme la ci
le vrai fuzzing demande nightly, cargo-fuzz et Linux, ou Docker : les commandes, le compte rendu des runs et la procedure en cas de faille sont dans fuzz/README.md

## en cas de probleme

| symptome | cause | quoi faire |
|---|---|---|
| exec: Address already in use (os error 48) | un autre programme ecoute deja sur ce port, souvent un exec oublie | arreter l'ancien serveur ou prendre un autre port, le meme des deux cotes ; le numero d'erreur depend du systeme |
| client: Connection refused (os error 61) | aucun serveur a cette adresse, ou pas encore pret | lancer exec, attendre listening on, puis verifier l'adresse et le port |
| fichier: BadHeader, code 1 | ce n'est pas un .pbc v1 valide : en-tete faux, fichier tronque ou trop long | verifier le fichier ; agents/ en contient deux valides |
| fichier: No such file or directory (os error 2) | chemin faux ; il est relatif au dossier courant | lancer depuis la racine du depot |
| run ou client sort avec le code 1 apres son rapport | un tour a fini en faute, nommee dans la ligne fault: | normal si le programme est fait pour ; sinon la trace et le gaz montrent ou il s'arrete |
| replay: digest differs from agents/demo-match.sha256 | le match, le monde ou un agent a change | si c'est voulu, regenerer l'empreinte (scripts/README.md) ; sinon chercher la regression |
| error: cannot update the lock file ... because --locked was passed to prevent this | Cargo.toml a change sans Cargo.lock | lancer cargo build sans --locked pour mettre a jour Cargo.lock, puis commiter les deux fichiers |
| scripts/demo.sh: line 3: set: pipefail: invalid option name | le script a des fins de ligne CRLF, invisibles apres pipefail | .gitattributes garde les .sh en LF ; sans modification locale a garder, git checkout -- scripts les remet |
| pas de reseau, par exemple en soutenance | les dependances, proptest compris, doivent deja etre dans le cache cargo | lancer cargo fetch --locked a l'avance, puis ajouter --offline aux commandes cargo (RELEASE.md) |
| [::1] ne repond pas | IPv6 desactive sur la machine | utiliser 127.0.0.1 |
| cargo fuzz echoue a l'edition de liens sous Windows | le runtime ASan de MSVC manque | Docker ou WSL, voir fuzz/README.md |

## releve de verification

| champ | valeur |
|---|---|
| date | 2026-10-26, Europe/Paris |
| systeme | macOS 27.0.1 (26A434), arm64, GNU bash 3.2.57 |
| outils | rustc 1.98.1, cargo 1.98.1, rustfmt 1.9.0, clippy 0.1.98, git 2.50.1 |
| commit de code verifie | 6430eaeabb438b495c766998d7bd6ecb0982f9ff sur main, apres la fusion de YUS-01 a YUS-08 ; premier releve sur dfd49d1, avant ces cartes |
| methode | clone propre dans un dossier neuf, git status vide, chaque commande de ce document lancee telle quelle sous bash ; l'echange d'ARCHITECTURE.md releve par un proxy entre client et serveur |

| section | resultat |
|---|---|
| fmt, clippy, build | code 0 |
| cargo test --locked | 226 tests passes, aucun echec, aucun test ignore ; les memes 226 avec --offline |
| tests par partie | arena 12, module arena 21, reseau et commandes 58, fuzz_seeds 3, invariants 10, interop 1, tous passes |
| --help, --version | code 0, palestre 0.1.0 |
| run | harvester : gaz 149, code 0 ; --repeat 2 --transcript : deux tours et leurs rappels ; target/fault.pbc : BadOpcode, gaz 9, trace [7], memoire nulle, code 1 |
| match | winner: agent 1, empreinte egale a agents/demo-match.sha256 ; un fichier refuse : BadHeader, rien sur stdout, code 1 |
| scripts | demo.sh : demo: ok ; replay.sh : ok sans argument et avec harvester puis idler ; un seul argument : usage et code 2 |
| exec et client | en IPv4 et en IPv6 : listening on, rapport identique a run, diff vide sur trois tours avec les rappels |
| depannage | port occupe, serveur absent, BadHeader, fichier absent, empreinte differente, Cargo.lock en retard, fins de ligne CRLF et mode hors ligne reproduits, avec les messages du tableau |
| non verifie ici | les variantes PowerShell de scripts/README.md et RELEASE.md, le fuzzing sous Windows (fuzz/README.md), une machine sans IPv6 |

a refaire sur la revision integree finale, avec le gel du 5 janvier prevu dans RELEASE.md

### reprise du 27 octobre, carte ALA-08

seulement les tests, la demo, le rejeu et les matchs de l'arene, depuis un clone propre de la branche alade/arena-interop, sur le meme poste et avec les memes outils
le code est celui de main, plus les deux tests d'arene de 18fdaa7

| section | resultat |
|---|---|
| fmt, clippy, build | code 0 |
| cargo test --locked | 228 tests passes, aucun echec, aucun test ignore ; les memes 228 avec --offline |
| tests par partie | arena 14, module arena 21 |
| scripts/demo.sh | code 0 : cargo test, cargo build, le match avec winner: agent 1, puis demo: ok |
| scripts/replay.sh | ok sans argument, empreinte c0a465bf...c7a8 ; ok avec harvester contre harvester, empreinte b21d2747...d7b1 |
| match nul | idler contre idler : end: turn 40, 0 agent(s) alive, winner: null (draw), code 0 |
| matchs de reference | les quatre de tests/interop/arena.md, joues deux fois chacun : sorties identiques, et les resultats du tableau |

run, exec et client et le depannage n'ont pas ete relances : leur resultat reste celui du releve ci-dessus
