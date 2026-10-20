# d-008 - client distant

date : 2026-10-20
auteur : dilan
statut : proposée
commits concernes : 142e28b (client, commande et tests)

## contexte

valider les callbacks du serveur demande un vrai client, encore absent
vincent reste proprietaire du client, avec dilan en revue ; alade revoit l'integration serveur

## options envisagees

- garder seulement les clients scripts des tests : peu de code, mais pas de commande utilisable contre un autre serveur
- ajouter un client avec Environment fourni : un peu plus de validation, mais callbacks reutilisables sans ajouter de monde au serveur

## ce que l'assistant ia a propose

implementer la dependance manquante avec execute_remote et la commande client <addr> <file.pbc>
reprendre l'environnement isole de run pour la commande et comparer les rapports locaux et distants

## ce que nous avons decide, et pourquoi

la seconde option est implementee, sans accord d'equipe suppose
le client conserve la session opaque, verifie SHA-256 et repond aux callbacks dans l'ordre
les erreurs de communication ne produisent aucun rapport, une faute SENSED reste une faute de tour
execute_remote possede une connexion pour un seul tour et renvoie TurnResult
les tests lancent les deux processus en IPv4 et IPv6, couvrent les callbacks et les fautes, et comparent les rapports avec run

relecture et comprehension de dilan : a verifier
reprise et relecture de vincent : a faire

## ce qui nous ferait changer d'avis

un vrai match exigeant plusieurs EXEC sur la meme connexion, ou une divergence avec un serveur externe
