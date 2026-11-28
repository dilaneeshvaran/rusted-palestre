# d-021 - documentation d'architecture et de reproduction

date : 2026-10-26
auteur : alade
statut : révisée
commits concernes : branche alade/architecture-docs, carte ALA-05 (ARCHITECTURE.md, REPRODUCIBILITY.md et leur releve de verification) ; aucun code modifie, commit de code verifie : dfd49d1 sur main ; mise a jour sur la branche alade/soutenance, code verifie : 6430eae ; le commit de main sera reporte dans l'index apres fusion

## contexte

la carte ALA-05 demande de rendre le projet comprehensible et executable depuis un clone propre : modules, flux de donnees et separation entre vm, monde et reseau, commandes et sorties attendues, demo, hasard fixe et rejeu, annulation sur faute, memoire persistante et rappels en langage simple, tests, fuzzing et depannage
elle est terminee quand un coequipier peut compiler, tester, jouer un match et lancer une execution distante avec la seule documentation ; chaque commande publiee doit etre verifiee, et le sujet fourni doit etre preserve
la carte commence le 16 novembre : cette entree est ecrite plus tot, sur main apres la fusion d'ALA-04, et le releve sera repris si les commandes changent d'ici le gel

deja present :
- scripts/README.md : demo, rejeu, regeneration de l'empreinte, exemple client et serveur, interoperabilite, variantes PowerShell
- agents/README.md : les deux programmes de demonstration ; fuzz/README.md : cibles, graines, runs et procedure en cas de faille
- RELEASE.md : controles depuis un clone propre en PowerShell, tests reseau, seance d'interoperabilite ; sa case documentation des modules et des commandes restait a cocher
- journal/ : les raisons de chaque choix ; le code a ses commentaires de documentation

manquant :
- aucune vue d'ensemble des modules ni du chemin des donnees : la separation vm, monde et reseau n'apparaissait que dans D-002, D-004, D-006, D-007 et D-011
- les commandes etaient dispersees, sans leurs codes de sortie ni le sens de chaque ligne de sortie
- le generateur de RAND et sa graine n'etaient ecrits que dans le code et dans D-011
- rien n'expliquait simplement l'annulation sur faute, la memoire persistante et les rappels
- ni depannage, ni releve de verification des commandes publiees
- README.md est le sujet du professeur : il se nomme lui-meme SUJET.md, et SPEC-PBC-v1.md renvoie a ce nom, absent du depot

## options envisagees

- remplacer README.md par une page du projet et renommer le sujet en SUJET.md sans changer un octet : la page d'accueil devient le guide et le renvoi de la spec fonctionne, mais le fichier du professeur change de nom
- garder README.md et ajouter ARCHITECTURE.md et REPRODUCIBILITY.md a la racine, a cote de RELEASE.md : le sujet ne bouge pas, mais il faut savoir ouvrir ces deux fichiers
- un dossier docs/ : range, mais un niveau de plus, alors que les autres documents de l'equipe sont a la racine ou dans le dossier qu'ils decrivent
- recopier les README existants dans un seul guide, ou les lier : un guide complet d'un bloc, ou une seule source par sujet
- publier les commandes en bash et en PowerShell, ou en bash seulement : l'equipe travaille sous Windows, mais le releve est fait sur un Mac sans PowerShell

## ce que l'assistant ia a propose

verifier ce qui existait avant d'ecrire : scripts/README.md, agents/README.md, fuzz/README.md et RELEASE.md couvraient deja la demo, le rejeu, le fuzzing et l'interoperabilite
renommer README.md en SUJET.md, puisque le sujet et la spec le nomment ainsi, et ecrire un README du projet ; alade a refuse : le sujet reste la page d'accueil, intact
deux fichiers a la racine : ARCHITECTURE.md (modules, environnements, chemin des donnees, echange reseau, un tour en langage simple, ou trouver chaque regle) et REPRODUCIBILITY.md (prerequis, build et tests, chaque commande avec sa sortie et son code de sortie, demo, hasard, rejeu, fuzzing, depannage, releve)
lier les README existants au lieu de les recopier, sauf les commandes necessaires pour compiler, tester, jouer un match et lancer une execution distante
un programme de 24 octets ecrit avec printf pour montrer une faute ; c'est celui du test run_reports_runtime_fault_and_restored_memory
copier chaque sortie depuis le vrai binaire, puis tout relancer depuis un clone propre, y compris chaque erreur du tableau de depannage
installer PowerShell pour verifier aussi les scripts .ps1 ; alade a prefere ne publier que des commandes bash et cargo, et renvoyer aux fichiers ou les variantes PowerShell sont deja verifiees par leurs auteurs

## ce que nous avons decide, et pourquoi

README.md et SPEC-PBC-v1.md restent intacts : la carte demande de preserver le sujet, et alade le garde comme page d'accueil
ARCHITECTURE.md et REPRODUCIBILITY.md sont a la racine, comme RELEASE.md, et chacun renvoie a l'autre
la documentation ne publie que des commandes verifiees sur ce poste ; PowerShell reste dans scripts/README.md et RELEASE.md, verifies sous Windows par vincent et dilan
aucun README existant n'est modifie : la nouvelle documentation les lie
chaque ligne de sortie montree a ete retrouvee telle quelle dans les sorties du clone propre, et chaque nom de fonction, de fichier ou de test cite a ete cherche dans le depot
le releve de REPRODUCIBILITY.md donne le commit verifie, le systeme et le resultat de chaque section : 174 tests, l'empreinte c0a465bf...c7a8, exec et client identiques a run en IPv4 et en IPv6, et chaque message de depannage reproduit
ce releve sera refait sur la revision integree finale, avec le gel du 5 janvier de RELEASE.md
mise a jour du 26 octobre, apres la fusion de YUS-01 a YUS-08 : gas_cost est passe dans src/decode.rs, la memoire, les sauts et la pile des retours dans src/vm_helpers.rs, EXEC envoie session, mem puis budget, et quatre fichiers de tests sont arrives (invariants, vm_helpers, net_messages, interop)
la documentation suit ces changements, l'echange reseau a ete releve par un proxy entre un vrai client et un vrai serveur, et le releve refait sur 6430eae donne 226 tests ; aucune commande ni sortie publiee n'a change

relecture et comprehension de alade : a completer par alade

revision du 28 novembre (D-029) : avant la remise en zip, README.md devient un guide court pour un premier clone et le sujet est renomme SUJET.md sans changer un octet, l'option ecartee ici

## ce qui nous ferait changer d'avis

un jury ou un enseignant qui attend un README du projet : le renommage en SUJET.md redeviendrait la meilleure option
une commande ou une sortie modifiee par l'interoperabilite ou par DIL-07 : il faudrait relancer le releve et corriger les exemples
un coequipier qui bloque en suivant la documentation seule : c'est le critere de la carte, la documentation serait a reprendre a cet endroit
