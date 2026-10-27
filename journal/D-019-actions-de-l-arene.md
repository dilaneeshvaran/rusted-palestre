# d-019 - actions de l'arene

date : 2026-10-26
auteur : alade
statut : proposée
commits concernes : branche alade/arena-actions, carte ALA-03 (World::act et tests des actions), ecrite sur alade/world-sensors puis rebasee sur main apres la fusion de la PR #19 (19a293f) ; code deja present : 12dad07 (arene de vincent, D-011) ; sur main : 2731f4a (PR #20) ; retouchee avec ALA-07 sans changer la decision (D-027)
relecteur prevu : dilan pour ALA-07

## contexte

la carte ALA-03 demande les regles d'action de E.4 : MOVE dans quatre directions contre le bord, les murs et les agents vivants, une energie de plus seulement pour un MOVE reussi, TAKE de cinq au plus, DROP et EAT bornes par la charge et en echec sur un argument negatif, eat_rate a 10 par defaut, un echec d'action distinct d'une faute vm
elle demande d'appliquer les actions directement sur de petits mondes, et des tests des succes, des echecs, de la conservation des ressources et des mutations exactes
vincent a ecrit ces regles le 21 octobre dans Turn::act (12dad07, D-011) : cette entree est ecrite apres ce code et ne traite que ce qui manquait

deja present :
- les quatre actions, relues une par une contre E.4, sans ecart
- eat_rate lu dans Setup, a 10 dans Setup::demo
- un echec rendu Ok(false) a la vm, jamais une faute ; BadAction et AlreadyActed restent dans la vm (tests/vm_turn.rs)
- tests/arena.rs : MOVE contre le bord, un mur, un agent vivant et des directions invalides, puis TAKE, DROP et EAT avec leurs bornes, tous par play et du bytecode

manquant :
- les actions ne s'appliquaient qu'a travers Turn, donc par la vm ou en construisant un Turn avec une graine et un Setup
- les tests ne regardaient que l'acteur et une case : rien ne montrait que le reste du monde ne bouge pas, ni que les ressources se conservent

## options envisagees

- garder les tests par play : rien a changer, mais un match par cas, et seuls l'acteur et une case sont verifies
- construire Turn dans les tests : aucun changement de code, mais une graine et un Setup pour chaque action
- deplacer le match de Turn::act dans World::act(&mut self, agent, kind, arg, eat_rate) -> bool, comme World::sense dans D-018 : une action s'applique sur un monde seul, et bool montre qu'un echec n'est jamais une faute
- rendre une information plus riche, comme la quantite deplacee ou la raison d'un echec : plus facile a tester, mais rien de cela n'est observable dans E.4, et la vm n'en ferait rien

## ce que l'assistant ia a propose

verifier les points de la carte dans src/arena.rs, tests/arena.rs et tests/vm_turn.rs avant d'ecrire : toutes les regles existaient, conformes a E.4
deplacer le match de Turn::act dans World::act sans changer une seule regle ; Turn::act ne fait plus que l'appeler avec le eat_rate du Setup
sept tests dans le module de tests d'ALA-02, chaque fois en comparant le monde entier a un monde attendu :
- MOVE reussi dans les quatre directions : seules la position et une energie changent ; a energie 1, l'agent tombe a 0 sans mourir, la mort vient du decrement de tour
- MOVE refuse sans aucun changement contre un mur, un agent vivant, le bord, et pour les directions 4, -1, i64::MIN et i64::MAX ; la case d'un agent mort devient accessible
- TAKE sur des cases a 0, 3, 5 et 7, avec des arguments 0, -1, i64::MIN et i64::MAX, toujours reussi
- DROP et EAT avec la meme table : 0, 3 et 4 exacts, 9 et i64::MAX bornes a la charge, -1 et i64::MIN en echec sans changement
- EAT avec les taux 0, 10 et i64::MAX, sans debordement
- conservation pour les quatre actions et huit arguments : seul EAT retire des ressources, exactement ce qu'il change en energie, et l'autre agent comme les autres cases ne bougent jamais
- par Turn : le eat_rate du Setup est bien utilise, et un echec revient Ok(false), jamais Err
trois mutants temporaires de World::act pour verifier que les tests echouent vraiment

## ce que nous avons decide, et pourquoi

World::act est retenue : une action s'applique et se teste sur un monde seul, sans vm, sans graine et sans Setup
le retour bool garde l'echec d'action distinct d'une faute par le type : World::act ne peut pas rendre de faute, et Turn::act rend toujours Ok
la methode reste privee, comme World::sense : les tests sont dans le module
le comportement ne change pas : tests/arena.rs et tests/agents.rs passent sans modification, et l'empreinte du match de demonstration reste c0a465bf...c7a8
les mutants ont echoue : un MOVE rate qui preleve une energie, TAKE sans limite de cinq, EAT a un taux de 10 code en dur ; le fichier a ensuite ete restaure
la branche est partie de alade/world-sensors, alors en relecture, pour reutiliser son module de tests sans conflit ; elle a ete rebasee sur main des la fusion de la PR #19 (19a293f)

relecture et comprehension de alade : a completer par alade, sur : pourquoi World::act rend un bool et pas un Result ; pourquoi un MOVE reussi a energie 1 ne tue pas l'agent ; pourquoi TAKE reussit sur une case vide ; dire aussi si la proposition a ete adoptee sans comprehension immediate

## ce qui nous ferait changer d'avis

une regle de E.4 lue autrement par un autre groupe, par exemple TAKE sur une case vide ou avec un argument negatif, que nous comptons comme un succes
des cases a capacite limitee ou plus de deux agents : MOVE et DROP devraient verifier plus que open et occupied
un match contre un serveur distant : le client appliquerait les actions avec World::act, qui deviendrait publique
