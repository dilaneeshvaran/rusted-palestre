# d-010 - sessions du client distant

date : 2026-10-21
auteur : vincent
statut : proposée
commits concernes : ce commit de la branche vincent/client-repeated-exec (RemoteSession et tests)

## contexte

la carte VIN-04 demande au client de gerer l'execution repetee
K.4 garde une session chargee jusqu'a la fermeture de la connexion : un programme soumis une fois peut recevoir plusieurs EXEC
execute_remote (D-008) ouvre la connexion, soumet le programme et execute un seul tour, puis abandonne la connexion

## options envisagees

- garder execute_remote et rouvrir une connexion par tour : aucun code, mais OPEN, SUBMIT et SHA-256 a chaque tour, et une nouvelle session a chaque fois
- ajouter un type de session qui garde la connexion : un type public de plus, mais un seul SUBMIT puis autant d'EXEC que voulu sur le meme identifiant
- donner une liste de tours a execute_remote : une seule fonction, mais la memoire d'un tour depend du RESULT precedent et l'appelant perd la main entre deux tours

## ce que l'assistant ia a propose

un type RemoteSession : open fait OPEN, READY, SUBMIT et verifie SESSION une seule fois, exec envoie un EXEC sur le meme identifiant et repond aux rappels jusqu'au RESULT
garder execute_remote comme raccourci d'un seul tour, pour que la commande client et les tests existants ne changent pas
laisser la memoire a l'appelant a chaque exec, puisque le serveur n'en garde aucune entre deux executions (K.9)
tester contre le vrai serveur (memoire reportee par l'appelant, faute de tour sans perte de session) et contre un serveur scripte (aucun second SUBMIT, meme identifiant dans chaque EXEC)
etendre le test de session opaque aux identifiants "007", "-" et 64 caracteres

## ce que nous avons decide, et pourquoi

la deuxieme option est implementee dans le perimetre de la carte VIN-04, sans validation collective declaree
elle leve la limite de D-008, ou une connexion ne servait qu'a un tour ; execute_remote garde sa signature
une faute de tour termine le tour, pas la session : le serveur revient dans l'etat Idle apres RESULT
une ERROR ou une coupure est rendue a l'appelant sans rapport ; si le serveur a ferme la connexion, les exec suivants echouent aussi
l'identifiant reste une chaine opaque, jamais convertie, renvoyee telle quelle dans chaque EXEC

relecture et comprehension de vincent : a verifier

## ce qui nous ferait changer d'avis

un match en reseau qui doit soumettre plusieurs programmes sur la meme connexion : il faudrait plusieurs sessions par connexion
un serveur externe qui ferme la connexion apres chaque RESULT, ce qui rendrait la reutilisation inutile
