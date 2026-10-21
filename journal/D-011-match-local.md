# d-011 - match local et scripts de demonstration

date : 2026-10-21
auteur : vincent
statut : proposée
commits concernes : 12dad07 sur main (arene, commande match et tests), 91ea6b1 sur main (scripts demo et replay)

## contexte

la carte « Add one-command demo and replay scripts » demande une commande unique pour les tests et le match idler contre harvester, un rejeu reproductible et un exemple client/serveur
le niveau minimal demande aussi ce match, mais src/arena.rs etait vide : aucun monde, aucune boucle de tours, aucune commande match
l'annexe E fixe les tours (E.2), les capteurs (E.3), les actions (E.4) et la victoire (E.5), mais pas le monde de depart
la carte a ete livree en deux PR, le match puis les scripts ; la partie scripts de cette entree a ete ajoutee apres la fusion des scripts, pour garder une entree par carte

## options envisagees

- monde lu depuis un fichier de carte : configurable, mais un format et un parseur de plus a ecrire et a tester
- monde de demonstration fixe dans le code, affiche au debut du match : rien a parser, mais une seule carte tant qu'aucun format n'existe
- pour l'atomicite : annuler chaque action a la main, ou cloner le monde avant chaque tour d'agent et le restaurer sur faute
- pour les scripts : bash seul (Linux et Git Bash), bash et PowerShell (deux fichiers, mais le shell de chaque poste), ou une sous-commande palestre demo (du code de production pour de l'outillage)
- pour le rejeu : comparer seulement deux executions entre elles, ou aussi a une empreinte enregistree dans le depot

## ce que l'assistant ia a propose

un module arena : Setup (carte, energie, turns_max, gas_budget, eat_rate, graine), World (grille, murs, ressources, deux agents) et play qui rend un MatchReport
un monde de demonstration fixe de 7x5 : trois murs, 18 ressources, premier agent en (0,0), second en (6,4), energie 40
cloner le monde avant chaque tour d'agent et le restaurer si le tour finit en faute ; la vm restaure deja la memoire (E.2)
garder les memoires des agents hors du monde pour que le tour emprunte les deux sans conflit
un seul flux RAND pour la partie, graine 1, tire dans l'ordre des tours comme LocalEnvironment, et non restaure sur faute
la commande palestre match <premier> <second> : reglages, carte, empreintes des programmes, une ligne par tour d'agent, fin, gagnant et SHA-256 du transcript
l'empreinte ne couvre pas la premiere ligne, qui contient les chemins des fichiers, pour rester identique d'une machine a l'autre
scripts/demo et scripts/replay en bash et en PowerShell, qui se placent a la racine du depot et s'arretent au premier echec avec le code 1
replay compare deux executions et l'empreinte de agents/demo-match.sha256, que le test CLI lit aussi ; .gitattributes garde les .sh en LF sous Windows
verifier les quatre scripts depuis un clone propre, et l'exemple client/serveur de scripts/README.md contre run

## ce que nous avons decide, et pourquoi

le monde fixe est retenu pour livrer le match du niveau minimal sans format de carte
ce choix est implemente a la demande de vincent, avant les scripts de demonstration, sans validation collective declaree
TAKE reussit meme sur une case vide, comme LocalEnvironment ; DROP et EAT n'echouent que sur un argument negatif (E.4)
un agent mort ne bloque plus et ne compte plus dans SENSE 7 et SENSE 13 ; le match s'arrete apres un tour complet des qu'il reste au plus un vivant (E.5)
le departage compare carried puis energy, y compris entre agents morts ; l'identifiant ne decide jamais
tests/arena.rs couvre les capteurs, les actions, la restauration sur faute, la mort, la fin, le departage, RAND et le resultat du match de demonstration
tests/cli.rs verifie que deux executions donnent la meme sortie et que l'empreinte ne depend pas du chemin des fichiers
les scripts existent en bash et en PowerShell : l'equipe est sous Windows, la CI et peut-etre le jury sous Linux
l'empreinte attendue n'est ecrite qu'a un endroit, agents/demo-match.sha256, lu par replay et par le test CLI
les quatre scripts ont tourne depuis un clone propre avec le code 0 ; un echec arrete le script avec le code 1, un mauvais usage de replay avec le code 2

relecture et comprehension de vincent : a verifier

## ce qui nous ferait changer d'avis

un besoin de plusieurs cartes ou de cartes fournies par le jury : il faudrait un format de carte
une regle de l'annexe E lue autrement par un autre groupe, par exemple TAKE sur une case vide ou le flux RAND
un match qui doit tourner contre un serveur distant : il faudrait brancher RemoteSession a la place de la vm locale
un poste de demonstration sans bash ni PowerShell : une sous-commande palestre demo remplacerait les scripts
