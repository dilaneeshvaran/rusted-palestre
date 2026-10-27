# architecture

ce document decrit le code de palestre tel qu'il est sur main : les modules, le chemin des donnees de chaque commande
et la frontiere entre la vm, le monde et le reseau
les regles elles-memes sont dans SPEC-PBC-v1.md, les raisons des choix dans journal/, les commandes dans REPRODUCIBILITY.md

## un paquet, une bibliotheque, une cli

un seul paquet cargo (D-001) : src/lib.rs expose les modules, src/main.rs porte la cli, et les tests de tests/ utilisent la bibliotheque comme n'importe quel appelant
la bibliotheque et le binaire sont sous #![forbid(unsafe_code)]

| module | role | spec | points d'entree |
|---|---|---|---|
| src/pbc.rs | chargeur du fichier .pbc ; BadHeader pour tout fichier refuse | A | Program::load |
| src/decode.rs | l'instruction a une adresse, sa taille et son cout en gaz | B.3, D | decode, Instruction, gas_cost |
| src/fault.rs | les seize fautes et leurs chaines exactes | B.5 | Fault |
| src/vm.rs | un tour complet : cycle de B.2, pile, restauration de la memoire | B, D | Machine::run_turn, TurnResult |
| src/vm_helpers.rs | memoire bornee, cibles de saut, pile des adresses de retour | B.1, B.4 | load, store, relative_target, absolute_target, push_return, pop_return |
| src/env.rs | les rappels SENSE, ACT et RAND vus par la vm | E.3, E.4 | Environment, LocalEnvironment |
| src/arena.rs | monde, capteurs, actions, tours du match, vainqueur | E | Setup, World, play, MatchReport |
| src/net/frame.rs | cadrage des trames, bornes verifiees avant d'allouer | K.2 | read_frame, write_frame |
| src/net/messages.rs | types de trames, messages JSON des deux cotes et leurs validations, codes d'erreur | K.3, K.8 | OPEN a ERROR, ErrorCode |
| src/net/callback.rs | lecture des reponses SENSED, ACTED et DREW | K.6 | parse_reply |
| src/net/server.rs | palestre exec : connexions, sessions, rappels envoyes au client | K | serve |
| src/net/client.rs | palestre client : session distante, reponses aux rappels | K | RemoteSession, execute_remote |
| src/main.rs | les commandes exec, run, client et match | | main |

## la vm ne connait ni le monde ni le reseau

Machine::run_turn recoit un programme, la memoire de l'agent, un budget et un &mut dyn Environment
pour la vm, SENSE, ACT et RAND sont trois methodes de ce trait : elle ne sait pas qui repond
chaque commande lui donne un autre environnement :

| environnement | fichier | commande | qui repond |
|---|---|---|---|
| LocalEnvironment | src/env.rs | run, client | une case isolee : energie 1, quatre voisins bloques, graine 1 |
| Turn | src/arena.rs | match | le monde du match, vu par l'agent qui joue |
| RemoteEnvironment | src/net/server.rs | exec | le client, a qui chaque rappel est envoye par le reseau |

Recorder, dans src/main.rs, enveloppe un autre environnement pour --transcript : il donne les memes reponses et note chaque rappel
les tests ont leurs doubles, comme Script dans tests/scripted_environment.rs ou Cell dans tests/agents.rs

ce que cela donne :
- run, match et exec executent le meme code de vm, donc un rapport local et un rapport distant se comparent ligne a ligne
- le monde et le reseau se testent sans la vm, et la vm sans eux
- le serveur n'a pas de monde (K.1) : il pose les questions du programme, le client y repond
- la vm restaure seule la memoire ; le monde est restaure par celui qui le possede, l'arene (D-004)

## chemin des donnees

    run    : fichier -> read_program -> Program::load -> Machine::run_turn <-> LocalEnvironment -> rapport
    match  : deux fichiers -> Program::load -> arena::play -> Machine::run_turn <-> Turn (World) -> MatchReport
    client : fichier -> RemoteSession::open -> exec <-> serveur, rappels recus <-> LocalEnvironment -> rapport
    exec   : trames -> Connection -> Program::load sur SUBMIT -> Machine::run_turn <-> RemoteEnvironment <-> client

read_program lit au plus 98308 octets, un de plus que le plus grand fichier valide : le chargeur refuse un fichier trop long sans le lire en entier
pour match, le sha256 final couvre toute la sortie entre la premiere ligne, qui contient les chemins, et la derniere, qui est l'empreinte elle-meme

### un echange entre client et serveur

une trame fait 1 octet de type, de 0x11 a 0x1D, puis 4 octets de longueur en big-endian, puis le contenu : du JSON, sauf SUBMIT qui porte les octets du .pbc
la longueur est verifiee avant toute allocation : 98307 octets au plus venant du client, 4194304 venant du serveur
l'echange d'un tour de harvester dans la case isolee, releve entre un vrai client et un vrai serveur, les 256 cellules de mem abregees :

    client                                        serveur
    OPEN    {"proto":1,"client":"palestre-cli"}   ->
                                                  <-  READY   {"proto":1,"spec":"PBC1","spec_version":"1.8.0","sessions_max":16}
    SUBMIT  les 239 octets de harvester.pbc       ->
                                                  <-  SESSION {"session":"c1_s1","pbc_sha256":"902df4ca...","code_len":99}
    EXEC    {"session":"c1_s1","mem":[0,...],"budget":1000}  ->
                                                  <-  SENSE   {"k":2}
    SENSED  {"value":1}                           ->
            ... un aller-retour par rappel, six SENSE pour ce tour
                                                  <-  RESULT  {"mem":[0,...],"gas_used":149,"fault":null,"act":null,"trace":[]}

les autres rappels suivent la meme forme : ACT {"kind":"MOVE","arg":0} et ACTED {"ok":false}, RAND {} et DREW {"value":...}
un capteur inconnu revient en SENSED {"fault":"BadSensor"}

le serveur lance un thread par connexion (D-006) ; chaque connexion a sa Machine, ses sessions, 16 au plus, et ses tampons
seul le compteur qui numerote les connexions est partage, par un entier atomique : aucun verrou
une connexion passe par trois etats : Greeting attend OPEN, Idle accepte SUBMIT et EXEC, Executing attend la reponse au rappel en cours
une erreur de protocole envoie ERROR puis ferme la connexion, sauf too_many_sessions et no_such_session qui la laissent ouverte (K.8)
le client garde sa connexion : un SUBMIT, puis autant d'EXEC que de tours (D-010) ; l'identifiant de session est opaque et renvoye tel quel

## un tour en langage simple

### la memoire persistante

chaque agent a 256 cellules i64 : c'est la seule chose que son programme garde d'un tour a l'autre
au debut de chaque tour, la pile de 64 valeurs et la pile de 16 adresses de retour sont videes, pc repart de 0 et le gaz de gas_budget
- run --repeat N : chaque tour repart de la memoire laissee par le precedent ; le premier part d'une memoire nulle
- match : chaque agent a sa propre memoire, gardee par play ; l'autre agent ne peut pas la lire
- exec : le serveur ne garde aucune memoire entre deux EXEC (K.9) ; le client envoie les 256 cellules dans EXEC et les recoit dans RESULT

### les rappels

SENSE k, ACT k et RAND sont des questions que le programme pose a son hote, dans l'ordre ou il les execute ; la vm attend chaque reponse avant de continuer
- une action qui echoue, comme MOVE contre un mur ou DROP -1, est une reponse normale : ok vaut false et le tour continue
- un capteur inconnu donne la faute BadSensor, rendue par l'environnement ; une action inconnue (BadAction) et un second ACT (AlreadyActed) sont vus par la vm elle-meme
- a distance, le serveur envoie la question au client et attend sa reponse ; une coupure ou une reponse invalide termine le tour sans RESULT, donc sans rapport
- le client repond avec LocalEnvironment, comme run : c'est pour cela que leurs sorties sont identiques

### l'annulation sur faute

une faute, par exemple POP sur une pile vide, une division par zero ou le gaz epuise, arrete le tour tout de suite
tout ce que le tour a change est annule :
- la memoire, par la vm : finish_turn remet la copie faite au debut du tour
- le monde, par l'arene : play_with clone le monde avant le tour de chaque agent et remet ce clone, positions, energie, charges et ressources comprises

ce qui reste decrit ce qui s'est passe : le gaz consomme, la trace, l'action tentee avec la reponse recue, et le nom de la faute
en match, le tour coute quand meme 1 d'energie ; un agent qui tombe a 0 ou moins meurt et depose sur sa case la charge qu'il avait avant le tour
un tirage RAND fait avant la faute reste consomme (D-011, D-020)

deux exemples verifies :
- le programme de faute de REPRODUCIBILITY.md ecrit 42 dans mem[0], trace 7, puis tombe sur un octet qui n'est pas un opcode : le rapport donne fault: BadOpcode, gas_used: 9 et trace: [7], et mem[0] vaut 0
- dans le test match_rolls_back_a_faulting_agent_until_both_die_in_a_draw de tests/cli.rs, l'agent 0 tente MOVE puis fait une faute : sa ligne dit act MOVE arg=2 ok=true, mais il est toujours en (0,0) et n'a perdu que l'energie du tour

## ou trouver chaque regle

| regle | code | tests |
|---|---|---|
| determinisme | la vm ne lit ni l'heure ni le systeme ; RAND vient de l'environnement, avec une graine fixe | tests/invariants.rs, tests/net_server.rs, tests/arena.rs, tests/cli.rs, tests/local_environment.rs |
| terminaison | run_loop preleve le gaz de chaque instruction, toutes sauf HALT coutent au moins 1, OutOfGas quand il manque | tests/vm_core.rs, tests/invariants.rs |
| atomicite du tour | finish_turn dans src/vm.rs, play_with dans src/arena.rs | tests/vm_turn.rs, tests/invariants.rs, tests/scripted_environment.rs, tests/arena.rs, module de tests de src/arena.rs |
| isolation de la memoire | load et store dans src/vm_helpers.rs : OutOfBounds hors de 0..=255, memoire intacte | tests/vm_helpers.rs, tests/vm_execution.rs, tests/invariants.rs |
| absence de panique | aucun unwrap, expect ni panic! hors des modules de tests | tests/invariants.rs, tests/fuzz_seeds.rs, fuzz/ |
| cout annonce | gas_cost dans src/decode.rs, seule source du cout, lue par run_loop | tests/vm_core.rs, tests/invariants.rs |
| decodage, puis gaz, puis execution (B.2) | run_loop dans src/vm.rs | tests/vm_core.rs |
| sauts et adresses de retour (B.4) | relative_target, absolute_target, push_return et pop_return dans src/vm_helpers.rs | tests/vm_helpers.rs |
| chargement et decodage | Program::load, decode | tests/pbc.rs, tests/decode.rs |
| capteurs, actions, vainqueur | World::sense, World::act, World::winner | module de tests de src/arena.rs, tests/arena.rs |
| trames et sessions | src/net/frame.rs, src/net/server.rs | tests/net_frame.rs, tests/net_server.rs |
| messages et validations (K.3, K.8) | src/net/messages.rs | tests/net_messages.rs |
| client, sessions repetees, sha256 du programme | RemoteSession dans src/net/client.rs | tests/net_client.rs, tests/cli.rs |
| resultats attendus de la spec, partageables entre groupes | tests/interop/, 27 programmes et 16 cas reseau | tests/interop.rs |

## pour aller plus loin

- SPEC-PBC-v1.md : la regle exacte de chaque opcode, capteur, action et message
- journal/README.md : l'index des decisions, dont D-002 (interfaces), D-004 (tour atomique), D-006 (sessions TCP), D-007 (rappels reseau) et D-011 (match)
- agents/README.md : les deux programmes de demonstration, instruction par instruction
- tests/interop/README.md et tests/YUS-05.md : le pack d'interoperabilite et les tests de proprietes
- tests/interop/arena.md : chaque regle de l'annexe E avec son test, nos lectures a comparer en seance et des matchs de reference
- REPRODUCIBILITY.md : compiler, tester, lancer chaque commande et rejouer le match
