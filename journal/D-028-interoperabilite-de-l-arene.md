# d-028 - interoperabilite de l'arene et demo finale

date : 2026-10-27
auteur : alade
statut : proposée
commits concernes : branche alade/arena-interop, carte ALA-08 (deux tests d'arene, tests/interop/arena.md, match nul et releve dans REPRODUCIBILITY.md) ; code verifie : 18fdaa7, les deux tests sur e6e1d3a, src/ identique a main ; le commit de main sera reporte dans l'index apres fusion ; entree a completer apres la seance d'interoperabilite
relecteur prevu : vincent

## contexte

la carte ALA-08 demande des cas de conformite, des tests de regression et des instructions de demo et de rejeu verifiees pour l'arene
elle demande de comparer capteurs, actions et annulation a des exemples de la spec, de jouer deux fois le meme match en comparant toute la sortie, de diagnostiquer les ecarts d'arene vus en interoperabilite locale ou en classe, d'ajouter un test pour chaque defaut confirme, de lancer le vrai script de demo, et de verifier qu'une faute garde l'action tentee mais annule le monde
elle est terminee quand l'arene n'a plus d'ecart connu avec la spec et que la demo documentee se reproduit
la carte commence le 23 novembre : cette entree est ecrite le 27 octobre, avant la seance en classe de decembre, dont la date n'est pas confirmee

deja present :
- capteurs, actions et annulation testes a leurs limites : 21 tests dans le module de src/arena.rs (D-018 a D-020) et 12 dans tests/arena.rs
- le meme match joue deux fois : demo_match_replays_identically_and_the_harvester_wins compare tout le MatchReport, tests/cli.rs compare stdout, scripts/replay.sh les empreintes et agents/demo-match.sha256
- une faute qui garde l'action tentee et annule le monde : trois tests, tous avec StackUnderflow
- scripts/demo.sh et replay.sh, verifies par vincent sous Windows (scripts/README.md), et REPRODUCIBILITY.md, verifie sur 6430eae (D-021)
- le pack de tests/interop ne voit pas l'arene, puisqu'un serveur n'a pas de monde (K) ; divergences.md n'a aucun ecart

manquant :
- aucun test d'arene ne fait une faute AlreadyActed : le second ACT n'est teste que dans la vm, ou aucun monde n'est annule
- DROP et EAT sans rien porter ne sont testes nulle part dans l'arene : les tests partent de 4 ou 5 ressources portees
- aucune fiche ne relie chaque regle de l'annexe E a son test, ni ne liste nos lectures a comparer en seance
- REPRODUCIBILITY.md decrit winner: null (draw) sans exemple verifie, et son releve date de 6430eae
- E.2 a E.5 relues contre src/arena.rs, regle par regle : aucun ecart, donc aucun defaut confirme ni test de regression a ecrire pour l'instant

## options envisagees

- des tests Rust cibles et une fiche en Markdown : rien de nouveau a lire, mais la fiche se tient a la main
- un pack JSON d'arene comme execution.json, avec monde, programme et monde attendu : echangeable, mais aucun format de monde commun entre groupes pour le lire, et un chargeur de plus a ecrire
- pour les tests, ecrire de nouveaux octets comme le reste de tests/arena.rs, ou reprendre les programmes du pack, que les autres groupes ont deja
- un match distant, avec play_with publique et RemoteSession::exec a la place de la vm (signal de D-020) : le seul moyen de faire tourner notre arene contre l'executeur d'un autre groupe, mais du code de production en plus, hors des livrables de la carte
- pour la verification : refaire tout le releve de REPRODUCIBILITY.md, ou seulement la demo, le rejeu et les tests, en le disant

## ce que l'assistant ia a propose

verifier chaque point de la carte dans le code, les tests, les scripts et git log avant d'ecrire : la plupart existaient deja
relire E.2 a E.5 contre src/arena.rs et chercher, pour chaque phrase normative, le test qui la verifie : deux cas sans test, le second ACT et DROP sans rien porter
deux tests dans tests/arena.rs avec les programmes du pack, second-action-charged (TAKE puis DROP) et ordered-callbacks (SENSE 7, RAND, DROP 3) : le gaz, la faute et l'action attendus sont ceux du pack, et le monde est verifie en plus
deux mutants temporaires de src/arena.rs pour verifier que ces tests servent : ne pas annuler le monde sur AlreadyActed, faire echouer DROP sans rien porter
tests/interop/arena.md : la table des regles et des tests, nos lectures, quatre matchs de reference joues deux fois chacun, et la marche a suivre en seance
un exemple de match nul dans REPRODUCIBILITY.md, et une reprise du releve limitee a la demo, au rejeu et aux tests, depuis un clone propre
les tests cibles et la fiche, sans match distant ; alade l'a retenu
ouvrir la PR maintenant et laisser la partie seance a completer, comme D-016 ; alade l'a retenu

## ce que nous avons decide, et pourquoi

deux tests cibles et une fiche : les regles deja testees ne sont pas reprises, et un pack JSON ne servirait a aucun autre groupe sans format de monde commun
les tests reprennent les programmes du pack : le meme fichier donne le meme gaz, la meme faute et la meme action que dans execution.json, et l'arene ajoute ce que la vm ne voit pas, le monde
les mutants ont echoue chacun sur son test, et sur lui seul : les 227 autres tests passaient, la suite ne voyait donc pas ces deux cas ; src/arena.rs a ensuite ete restaure
les matchs de reference sont presentes comme nos sorties, pas comme des attentes de la spec : seules les morts des idler au tour 40 se retrouvent a la main
pas de match distant dans cette carte : il change src/arena.rs et la cli, et la seance peut se faire sans lui
depuis un clone propre de 18fdaa7 : 228 tests, aussi hors ligne ; demo.sh finit par demo: ok ; replay.sh donne c0a465bf...c7a8, et ok avec harvester contre harvester ; idler contre idler donne winner: null (draw)
la reprise du releve de REPRODUCIBILITY.md dit ce qui a ete relance, et que run, exec, client et le depannage ne l'ont pas ete
la partie seance reste ouverte : comparer nos lectures et les matchs de reference avec les autres groupes, remplir divergences.md et ajouter un test pour chaque ecart confirme

relecture et comprehension de alade : a completer par alade, sur : pourquoi le monde est annule sur AlreadyActed alors que le rapport garde la premiere action ; pourquoi DROP reussit sans rien porter ; pourquoi un mutant qui passe toute l'ancienne suite justifie un test de plus ; dire aussi si la proposition a ete adoptee sans comprehension immediate

## ce qui nous ferait changer d'avis

un ecart d'arene constate en seance : une fiche dans divergences.md, un test qui le reproduit, puis D-019 ou D-020 passe a révisée si c'est une lecture de la spec
un groupe qui veut comparer des matchs complets sur son propre monde : il faudrait un format de carte (D-011) ou le match distant
un jury qui fournit ses propres agents ou ses propres cartes : les matchs de reference ne suffiraient plus
