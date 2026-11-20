# questions d'entrainement

lire la question, repondre a voix haute sans notes, puis verifier dans le code indique
le decodeur, l'endianness, la memoire, les sauts, les trames et le protocole ont deja leurs explications et exercices corriges
dans tests/defense-yussef/oral-et-exercices.md : ils ne sont pas repris ici
les questions suivent le chapeau du sujet : navigation, conformite, spec v2, interoperabilite, concurrence et reseau

## tirer une entree du journal

    f=(journal/D-*.md); echo "${f[RANDOM % ${#f[@]}]}"

le jury attend, sans notes :
1. resumer la decision
2. montrer le code qui l'implemente
3. expliquer l'alternative ecartee, et savoir en ecrire le debut
4. montrer dans git log que la decision precede le code ou l'accompagne

D-017 a D-020 ont existe en double apres la PR #22 : les entrees de yussef ont ete renumerotees D-023 a D-026 (regle de D-015, numeros reserves par D-027), par un renommage que git log --follow suit jusqu'a 907139e

## chargeur, src/pbc.rs

- navigation : ou un fichier d'un octet de trop est-il refuse ?
  Program::load compare la taille du fichier a celle que donnent ses champs, avant d'allouer quoi que ce soit
- conformite : pourquoi BadHeader n'apparait-il jamais dans le rapport d'un tour ?
  c'est une erreur de chargement : un programme qui ne charge pas n'est pas execute (B.5)
- navigation : pourquoi run lit-il au plus 98308 octets ?
  read_program dans src/main.rs : un octet de plus que le plus grand fichier valide suffit pour le refuser sans tout lire

## coeur de la vm, src/vm.rs et src/vm_helpers.rs

- navigation : ou le gaz est-il preleve, et pourquoi avant l'execution ?
  run_loop lit gas_cost, puis rend OutOfGas si le reste ne suffit pas ; sur une pile pleine sans gaz, la faute est donc OutOfGas
  (tests/vm_core.rs : out_of_gas_takes_precedence_over_overflow_on_a_full_stack)
- navigation : ou la memoire est-elle restauree apres une faute ?
  run_turn_with_decoder copie la memoire au debut du tour, finish_turn la remet si le tour echoue
- references : run_turn recoit memory: &mut [i64; MEMORY_SIZE] ; pourquoi une reference mutable ?
  la memoire appartient a l'appelant, qui la garde d'un tour a l'autre ; l'emprunt ne dure que le tour, et TurnResult en rend une copie
- conformite : un JZ vers une cible hors du code, avec une valeur non nulle sur la pile ?
  pas de faute : la cible n'est verifiee que si le saut a lieu (B.4) ; tests/interop/programs/conditional-invalid-target-not-taken.pbc
- conformite : que vaut GAS au premier pas, avec un budget de 1000 ?
  998 : son propre cout de 2 est deja preleve (B.7)

## environnement, src/env.rs

- pourquoi EnvironmentError a-t-il trois variantes ?
  Fault arrete le tour avec un rapport ; Io et InvalidResponse l'arretent sans rapport (D-002)
- que repond LocalEnvironment a SENSE 8, et pourquoi ?
  15 : ses quatre voisins sont bloques, la case est isolee
- une action qui echoue est-elle une faute ?
  non : act rend Ok(false) ; un second ACT dans le meme tour est AlreadyActed, vu par la vm

## arene, src/arena.rs

- navigation : ou le monde est-il restaure apres une faute ?
  play_with remet l'instantane pris avant le tour de l'agent, puis applique quand meme end_turn
- references : Turn garde un &'a mut World ; peut-on toucher au monde pendant le tour ?
  non, le compilateur le refuse : Turn emprunte le monde jusqu'a la fin de l'appel, et play_with ne le restaure qu'apres
- conformite : pourquoi le test de fin est-il fait entre deux tours ?
  E.5 : un tour commence est joue en entier, meme si un agent meurt au milieu
- conformite : comment le vainqueur est-il choisi ?
  World::winner compare (carried, energy) ; une egalite donne winner null, jamais l'identifiant
- interoperabilite : un autre groupe rembobine RAND sur faute ; quelle sortie change ?
  les tirages des agents suivants ; tests/arena.rs : a_fault_does_not_rewind_the_rand_stream

## serveur et concurrence, src/net/server.rs

- concurrence : pourquoi aucun Mutex ?
  chaque connexion possede sa Machine, ses sessions et ses tampons ; seul le compteur des connexions est partage, par un AtomicU64
- concurrence : pourquoi un thread par connexion, plutot qu'async ou un pool ?
  async est interdit par le sujet ; D-006 compare aussi la table partagee sous verrou et le pool fixe avec mpsc
- reseau : quels messages sont permis dans l'etat Idle ?
  SUBMIT et EXEC : State::permits
- reseau : le client coupe pendant un SENSE ; que repond le serveur ?
  rien : execute s'arrete sans envoyer RESULT ; c'est l'exercice 3 de yussef

## client, src/net/client.rs

- pourquoi verifier pbc_sha256 dans SESSION ?
  pour savoir que le serveur a charge exactement nos octets : RemoteSession::open compare le SHA-256 du programme envoye
- pourquoi l'identifiant de session reste-t-il une chaine ?
  il est opaque (K.4) : on le renvoie tel quel ; nos identifiants ressemblent a c1_s1
- pourquoi la sortie du client est-elle identique a celle de run ?
  il repond avec le meme LocalEnvironment et affiche le meme rapport ; l'identifiant de session va sur stderr

## commandes, src/main.rs

- pourquoi run sort-il avec le code 1 quand un tour fait une faute ?
  run_turns signale le tour en faute, et main rend ExitCode::FAILURE apres avoir affiche tous les tours
- pourquoi l'empreinte du match ignore-t-elle la premiere ligne ?
  elle contient les chemins des fichiers, qui changent d'une machine a l'autre

## tests et fuzzing

- un test de proprietes qui passe prouve-t-il l'invariant ?
  non : c'est une campagne generee, pas une preuve exhaustive (tests/YUS-05.md)
- que faire si le fuzzing trouve une faille ?
  copier l'entree dans fuzz/seeds sous un nom en crash-, voir tests/fuzz_seeds.rs echouer, corriger, garder la graine (fuzz/README.md)

## exercices au clavier

dans une copie de travail, puis retablir le code ; les resultats ci-dessous ont ete obtenus sur 6430eae, depuis un clone propre
predire les tests touches avant de lancer cargo test --locked --offline

### changer le cout de SHR de 6 a 5

ou : gas_cost dans src/decode.rs
resultat : 6 echecs
- tests/decode.rs : every_opcode_has_the_instruction_size_and_gas_from_b3, la table B.3
- tests/vm_execution.rs : shifts_cover_signed_values_and_every_count_boundary
- tests/agents.rs : harvester_branches_have_a_fixed_callback_order_and_gas et run_command_executes_both_demo_files, car harvester utilise SHR
- tests/cli.rs : match_prints_the_setup_and_winner_and_replays_with_the_same_digest, car le gaz entre dans l'empreinte
- tests/interop.rs : exchange_pack_matches_local_vm_and_server, car le pack attend le gaz de la spec

### changer la limite de TAKE de 5 a 3

ou : TAKE_MAX dans src/arena.rs
resultat : 5 echecs, dont les deux controles de l'empreinte du match de demonstration
- module de tests de src/arena.rs : take_picks_up_at_most_five_resources_whatever_its_argument et death_drops_the_load_on_the_cell_where_the_turn_ends_even_after_a_fault
- tests/arena.rs : take_drop_and_eat_respect_their_limits et demo_match_replays_identically_and_the_harvester_wins
- tests/cli.rs : match_prints_the_setup_and_winner_and_replays_with_the_same_digest

### spec v2 : ajouter INC

INC, opcode 0x16, libre en v1 : a -- a+1, enveloppant, 2 de gaz
ou : l'enum Instruction, decode et gas_cost dans src/decode.rs, puis l'execution dans src/vm.rs, a cote de NEG
resultat de reference : le code compile, et un seul test echoue, every_opcode_has_the_instruction_size_and_gas_from_b3 dans tests/decode.rs, qui attend encore BadOpcode pour 0x16
finir en mettant ce test a jour, puis en ajoutant un test de INC sur i64::MAX, qui doit rendre i64::MIN
