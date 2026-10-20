# d-007 - callbacks reseau

date : 2026-10-20
auteur : dilan
statut : proposée
commits concernes : 40f3e86 (callbacks), 142e28b (fautes partagees avec le client), c65e028 (tampons, transcripts et coupures)

## contexte

tester Executing avec la vraie vm demande des callbacks SENSE, ACT et RAND
leur traitement doit garder les allocations hors de la boucle du tour

## options envisagees

- utiliser serde_json pour toutes les reponses : moins de code, mais les chaines echappees peuvent allouer pendant le tour
- lire les trois schemas fixes avec un petit lecteur : plus de validation a tester, mais aucun tampon dynamique interne

## ce que l'assistant ia a propose

la premiere version utilisait serde_json pour les reponses, puis le controle des allocations a conduit au lecteur fixe
reserver les tampons avant run_turn, accepter seulement la reponse du callback en cours et construire RESULT apres le tour

## ce que nous avons decide, et pourquoi

RemoteEnvironment envoie le callback puis bloque jusqu'a sa reponse exacte
ce choix est implemente dans le perimetre demande par dilan, sans validation collective declaree
le lecteur fixe accepte un champ value, fault ou ok selon le message, y compris les noms ASCII echappes
il refuse les reponses ambiguës, BadHeader et les valeurs hors bornes sans allocation
une faute runtime donne un RESULT ; une reponse invalide ou une coupure termine la connexion sans RESULT
Ok(false) dans ACTED reste un echec d'action normal, la limite d'un ACT est geree par la vm
la vm restaure sa memoire sur faute ; le client reste responsable de l'instantane du monde
ERROR est construit hors boucle apres une erreur de protocole, la fermeture de transport peut empecher son envoi
les tests verifient l'ordre des callbacks, le rejeu identique, les limites, les coupures et la stabilite du tampon sortant

le tampon sortant appartient maintenant a la connexion et sert a plusieurs EXEC
les tests comparent aussi les trames completes entre connexions, couvrent tous les capteurs et actions, et coupent chaque type de reponse a chaque position
un test de vrais echanges maximaux verifie les adresses et capacites des tampons entrant et sortant
ce controle complete la lecture du chemin d'execution, sans compteur global d'allocations
src/net/server.rs porte l'echange, src/net/callback.rs la lecture fixe et tests/net_server.rs les cas reseau

relecture et comprehension de dilan : a verifier

## ce qui nous ferait changer d'avis

une evolution des schemas ou un lecteur JSON avec stockage fourni disponible dans les dependances autorisees
