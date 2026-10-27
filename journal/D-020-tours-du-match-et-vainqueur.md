# d-020 - tours du match, annulation et vainqueur

date : 2026-10-26
auteur : alade
statut : proposée
commits concernes : branche alade/match-turns, carte ALA-04 (play_with, World::winner, tests du coordinateur par tours scriptes, match reel avec faute et match nul), ecrite sur alade/arena-actions alors en relecture ; code deja present : 12dad07 (arene et commande match de vincent, D-011) ; sur main : dfd49d1 (PR #21) ; retouchee avec ALA-07 sans changer la decision (D-027)
relecteur prevu : dilan pour ALA-07

## contexte

la carte ALA-04 demande le coordinateur de match local de E.2 et E.5 : agents vivants dans l'ordre croissant d'identifiant a partir du tour 1, instantane avant chaque tour d'agent, restauration sur faute sans toucher au gaz, a la trace ni a l'action tentee, decrement d'energie meme apres une faute, depot de la charge a la mort, test de fin apres un tour complet, vainqueur par carried puis energy, sinon winner null
elle conseille de tester d'abord l'ordre des tours et l'annulation avec des issues de tour scriptees, puis de brancher le vrai executeur de tour et de donner a dilan le branchement de la commande match
elle est terminee quand de vrais programmes en bytecode finissent un match, avec des cas de faute, de mort et de match nul testes
vincent a ecrit cette boucle le 21 octobre dans play (12dad07, D-011) : cette entree est ecrite apres ce code et ne traite que ce qui manquait

deja present :
- les regles de E.2 et E.5, relues une par une dans play, sans ecart
- le vrai executeur : play appelait Machine::run_turn, qui restaure deja la memoire sur faute
- la commande palestre match dans src/main.rs, qui appelle arena::play et affiche MatchReport : rien de plus a donner a dilan
- tests/arena.rs : faute apres TAKE et MOVE, mort et depot, fin a turns_max, agent mort pendant le tour, departage dans trois cas, match de demonstration

manquant :
- play appelait la vm directement : aucun tour scripte possible sans ecrire de bytecode
- quatre mutants de play passaient toute la suite : departage par energy avant carried, un seul instantane par tour au lieu d'un par agent, depot a la mort sur la case du debut du tour, flux RAND rembobine sur faute
- aucun match avec de vrais fichiers ne montrait une faute ni un match nul

## options envisagees

- garder play et tout tester par du bytecode : rien a changer, mais un programme par cas, et le conseil de la carte reste inapplicable
- un trait TurnRunner avec une implementation vm et une scriptee : explicite, mais un trait et deux types pour un seul double de test
- une fermeture FnMut(agent, &mut dyn Environment) -> Result<TurnResult, EnvironmentError> passee a une fonction privee play_with, play lui donnant la vm et les memoires : la forme de run_turns dans src/main.rs
- pour le vainqueur : le laisser dans play et le tester par des matchs, ou le deplacer dans World::winner comme sense et act (D-018, D-019)
- pour RAND : garder le choix de D-011, un flux qui n'est pas restaure sur faute, ou mettre la graine dans l'instantane

## ce que l'assistant ia a propose

verifier chaque point de la carte dans src/arena.rs, src/main.rs, tests/arena.rs, tests/cli.rs et git log avant d'ecrire : toutes les regles existaient, conformes a E.2 et E.5
essayer des mutants temporaires de play contre la suite existante pour trouver ce qu'elle ne voit pas : les quatre du contexte passaient tous les tests
deplacer la boucle de play dans play_with(setup, run_turn) sans changer une seule regle ; play ne fait plus que donner la vm et les deux memoires
deplacer le departage dans World::winner, tel quel
dans le module de tests de src/arena.rs, une fonction scripted qui joue une liste de tours (agent attendu, action, faute) a la place de la vm : elle panique sur un tour non prevu, verifie que toute la liste est jouee, et chaque tour trace SENSE 5 et SENSE 6
cinq tests :
- l'ordre sur trois tours : chaque tour voit son numero et son identifiant, de 1 a turns_max
- une mort au tour 1, de l'agent 0 puis de l'agent 1 : l'autre agent joue quand meme ce tour, et aucun tour 2 n'est demande
- une faute apres MOVE, TAKE, DROP ou EAT, de l'agent 0 puis de l'agent 1 : le monde final est celui du meme match avec un tour inactif a la place, et le rapport garde l'action tentee avec ok = true
- la mort apres un MOVE depose la charge sur la nouvelle case, et apres un MOVE annule par une faute sur l'ancienne
- World::winner sur six paires (carried, energy), dont carried contre energy, deux morts et les extremes de i64 : echanger les agents echange le vainqueur, et un nul reste nul
dans tests/arena.rs, un tirage RAND puis une faute de l'agent 0 : l'agent 1 recoit la valeur suivante du flux
dans tests/cli.rs, palestre match entre un vrai fichier qui fait MOVE, TRACE puis une faute, et agents/idler.pbc : chaque tour est annule, les deux agents meurent au tour 40, winner null
relancer les mutants sur la nouvelle suite

## ce que nous avons decide, et pourquoi

play_with est retenue : la carte demandait des issues de tour scriptees, et une fermeture suffit, comme pour run_turns dans src/main.rs ; un trait n'apporterait qu'un type de plus
la fonction reste privee : les tests sont dans le module, et la commande match n'utilise que play, dont la signature ne change pas
World::winner est retenue : le departage se teste sur un monde seul, sans match, comme sense et act
le flux RAND reste hors de l'instantane, comme dans D-011 ; un test le fixe maintenant, puisqu'un autre choix changerait les traces
le comportement ne change pas : les tests existants passent sans modification, et l'empreinte du match de demonstration reste c0a465bf...c7a8
les mutants ont echoue : energy avant carried sur le test du vainqueur, l'instantane par tour sur le test de la faute, le depot sur la case du debut du tour sur le test de la mort, RAND rembobine sur le test de tests/arena.rs ; le fichier a ensuite ete restaure
un cinquieme mutant, le test de fin apres chaque agent, etait deja vu par quatre tests existants ; il fait aussi echouer trois nouveaux tests, dont deux par scripted, qui remarque le tour qui n'a pas ete joue
la branche est partie de alade/arena-actions, en relecture, pour reutiliser son module de tests sans conflit ; elle a ete rebasee sur main apres la fusion d'ALA-03 (2731f4a)

relecture et comprehension de alade : a completer par alade, sur : pourquoi un instantane par agent et pas un par tour ; pourquoi une fermeture plutot qu'un trait TurnRunner, et pourquoi elle recoit un &mut dyn Environment ; pourquoi le flux RAND n'est pas restaure sur faute ; ou se fait le test de fin, et pourquoi entre deux tours ; dire aussi si la proposition a ete adoptee sans comprehension immediate

## ce qui nous ferait changer d'avis

un match contre des serveurs distants : play_with deviendrait publique, et son erreur devrait accepter la ClientError que rend RemoteSession::exec ; chaque memoire resterait du cote de l'executeur
plus de deux agents : passer un agent mort deviendrait observable, et le departage devrait classer plus de deux agents
un autre groupe qui restaure RAND sur faute : nos traces divergeraient des qu'un agent tire puis faute, et il faudrait relire E.2 ensemble
