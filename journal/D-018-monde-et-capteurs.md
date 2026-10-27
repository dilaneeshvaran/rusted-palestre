# d-018 - monde et capteurs

date : 2026-10-26
auteur : alade
statut : proposée
commits concernes : branche alade/world-sensors, carte ALA-02 (World::sense et tests des capteurs) ; code deja present : 12dad07 (arene de vincent, D-011) ; sur main : 19a293f (PR #19) ; retouchee avec ALA-07 sans changer la decision (D-027)
relecteur prevu : dilan pour ALA-07

## contexte

la carte ALA-02 demande l'etat du monde et les capteurs de E.3 sans la vm : etat de l'arene, requetes de grille, agents et capteurs, appeles directement sur des mondes construits a la main
elle est terminee quand chaque capteur a des tests aux limites et des resultats deterministes
vincent a ecrit l'arene le 21 octobre pour le match de demonstration (12dad07, D-011) : cette entree est ecrite apres ce code et ne traite que ce qui manquait

deja present sur main :
- etat : Setup, World et Agent dans src/arena.rs ; World::new refuse une grille, un mur, une ressource ou un depart invalide
- requetes de grille : cell, open, occupied, living et mask, privees, et resource_at, publique
- capteurs : les quatorze de E.3, relus un par un contre la spec, sans ecart

manquant :
- les capteurs etaient dans Turn::sense, qui demande &mut World, la graine de RAND et Setup : on ne les atteignait que par la vm et play
- tests/arena.rs les teste par du bytecode, sur une grille 4x3 au tour 1, et 7 et 13 avec un agent mort ; aucun test aux limites par capteur

## options envisagees

- continuer par play et du bytecode, comme tests/arena.rs : rien a changer, mais un programme et un match par cas, et un echec ne dit pas quel capteur se trompe
- construire Turn dans les tests : aucun changement de code, mais lire un capteur demande un &mut World et une graine
- deplacer le match des capteurs dans une methode World::sense(&self), testee dans un module de tests interne : le capteur devient une lecture pure, et les tests modifient les champs prives pour construire leurs mondes
- rendre sense ou les champs de World publics pour tester depuis tests/ : plus de surface, et des mondes invalides constructibles hors du module

## ce que l'assistant ia a propose

verifier les livrables de la carte dans src/arena.rs et dans git log avant d'ecrire : etat, grille, agents et capteurs existaient, conformes a E.3
deplacer le match de Turn::sense dans World::sense(&self, agent, sensor, turn, turns_max) sans changer une seule reponse ; Turn::sense ne fait plus que l'appeler
un premier module de tests dans src/arena.rs, comme dans src/vm.rs, avec neuf tests :
- 0, 1, 10 et 11 sur les grilles 2x1, 1x2 et 256x256, coins compris
- 2, 3, 4 et 6 : chaque agent lit son energie, sa charge, sa case et son identifiant, avec une case a 1000 dont TAKE ne prendrait que 5
- 5 et 12 au premier et au dernier tour
- 7 a travers une colonne de murs sans passage, entre voisins, entre coins opposes de 256x256, et -1 apres la mort de l'autre
- 8 dans les coins, dans une grille d'une colonne ou l'autre agent ne compte pas comme un mur, et muree des quatre cotes
- 9 : presence et non quantite, rien hors de la grille, la case de l'agent dans 4 mais pas dans 9
- 13 : agent voisin vivant, mort, ou en diagonale
- la garantie de E.3 : pour chaque placement des deux agents sur une grille 3x3 avec un mur central, vivant ou mort, et chaque direction, SENSE 8 | SENSE 13 predit exactement le succes de MOVE
- deux mondes construits avec le meme Setup rendent les memes reponses pour les 256 capteurs, et 14 a 255 rendent BadSensor
deux mutants temporaires de World::sense pour verifier que les tests echouent vraiment

## ce que nous avons decide, et pourquoi

World::sense est retenue : &self garantit qu'un capteur ne modifie jamais le monde, et un test lit un capteur sans vm, sans graine et sans Setup
la methode reste privee : les tests sont dans le module, et aucun appelant hors de src/arena.rs n'en a besoin pour l'instant
le comportement ne change pas : tests/arena.rs et tests/agents.rs passent sans modification, et l'empreinte du match de demonstration reste c0a465bf...c7a8
les mutants ont echoue : SENSE 8 comptant les agents comme des murs fait echouer le test du masque bloque, SENSE 7 ignorant la mort de l'autre fait echouer le test de distance ; le fichier a ensuite ete restaure
le test de prediction relie 8 et 13 a MOVE : il echouerait si un masque ou le deplacement s'ecartait de E.3

relecture et comprehension de alade : a completer par alade, sur : pourquoi &self suffit a garantir qu'un capteur ne modifie pas le monde ; pourquoi SENSE 8 | SENSE 13 predit le succes de MOVE ; pourquoi les tests sont dans le module de src/arena.rs et pas dans tests/ ; dire aussi si la proposition a ete adoptee sans comprehension immediate

## ce qui nous ferait changer d'avis

un match contre un serveur distant : le client devra repondre aux SENSE depuis le monde, et World::sense deviendrait publique
plus de deux agents : 1 - agent ne designe plus l'autre agent, et SENSE 7 devrait choisir lequel mesurer
une evolution de E.3, par exemple un nouveau capteur : il s'ajoute dans World::sense, et la borne 13 de la vm et de ces tests change avec lui
