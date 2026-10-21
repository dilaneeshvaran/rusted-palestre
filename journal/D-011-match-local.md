# d-011 - match local

date : 2026-10-21
auteur : vincent
statut : proposée
commits concernes : ce commit de la branche vincent/local-match (arene, commande match et tests)

## contexte

le niveau minimal demande un match entre deux agents .pbc, et la carte des scripts de demonstration en depend
src/arena.rs etait vide : aucun monde, aucune boucle de tours, aucune commande match
l'annexe E fixe les tours (E.2), les capteurs (E.3), les actions (E.4) et la victoire (E.5), mais pas le monde de depart

## options envisagees

- monde lu depuis un fichier de carte : configurable, mais un format et un parseur de plus a ecrire et a tester
- monde de demonstration fixe dans le code, affiche au debut du match : rien a parser, mais une seule carte tant qu'aucun format n'existe
- pour l'atomicite : annuler chaque action a la main, ou cloner le monde avant chaque tour d'agent et le restaurer sur faute

## ce que l'assistant ia a propose

un module arena : Setup (carte, energie, turns_max, gas_budget, eat_rate, graine), World (grille, murs, ressources, deux agents) et play qui rend un MatchReport
un monde de demonstration fixe de 7x5 : trois murs, 18 ressources, premier agent en (0,0), second en (6,4), energie 40
cloner le monde avant chaque tour d'agent et le restaurer si le tour finit en faute ; la vm restaure deja la memoire (E.2)
garder les memoires des agents hors du monde pour que le tour emprunte les deux sans conflit
un seul flux RAND pour la partie, graine 1, tire dans l'ordre des tours comme LocalEnvironment, et non restaure sur faute
la commande palestre match <premier> <second> : reglages, carte, empreintes des programmes, une ligne par tour d'agent, fin, gagnant et SHA-256 du transcript
l'empreinte ne couvre pas la premiere ligne, qui contient les chemins des fichiers, pour rester identique d'une machine a l'autre

## ce que nous avons decide, et pourquoi

le monde fixe est retenu pour livrer le match du niveau minimal sans format de carte
ce choix est implemente a la demande de vincent, avant les scripts de demonstration, sans validation collective declaree
TAKE reussit meme sur une case vide, comme LocalEnvironment ; DROP et EAT n'echouent que sur un argument negatif (E.4)
un agent mort ne bloque plus et ne compte plus dans SENSE 7 et SENSE 13 ; le match s'arrete apres un tour complet des qu'il reste au plus un vivant (E.5)
le departage compare carried puis energy, y compris entre agents morts ; l'identifiant ne decide jamais
tests/arena.rs couvre les capteurs, les actions, la restauration sur faute, la mort, la fin, le departage, RAND et le resultat du match de demonstration
tests/cli.rs verifie que deux executions donnent la meme sortie et que l'empreinte ne depend pas du chemin des fichiers

relecture et comprehension de vincent : a verifier

## ce qui nous ferait changer d'avis

un besoin de plusieurs cartes ou de cartes fournies par le jury : il faudrait un format de carte
une regle de l'annexe E lue autrement par un autre groupe, par exemple TAKE sur une case vide ou le flux RAND
un match qui doit tourner contre un serveur distant : il faudrait brancher RemoteSession a la place de la vm locale
