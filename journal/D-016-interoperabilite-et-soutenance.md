# d-016 - interoperabilite du client et preparation de la soutenance

date : 2026-10-22
auteur : vincent
statut : proposée
commits concernes : branche vincent/client-interop, PR de la carte VIN-08 (options --repeat et --transcript, test du client contre notre serveur, procedure et materiel pour alade) ; entree a completer apres la seance d'interoperabilite

## contexte

la carte VIN-08 demande de tester le vrai client contre notre serveur et ceux des autres groupes, avec des EXEC repetes et des sessions non numeriques
elle demande aussi de garder le transcript exact de chaque ecart, de corriger avant le 18 decembre et de remettre a alade un materiel verifie avant le 22 decembre
la commande client ne faisait qu'un EXEC et n'affichait pas les rappels : impossible de montrer des EXEC repetes ou un transcript a un autre groupe
la seance d'interoperabilite n'a pas encore de date ; la soutenance et ses repetitions sont en janvier

## options envisagees

- un client de controle a part pour la seance : format libre, mais un second client a maintenir, qui n'est pas celui que l'on teste
- des options sur run et client : un seul code, et des sorties locale et distante comparables ligne a ligne
- enregistrer les trames brutes : exact a l'octet, mais illisible pendant la seance ; le transcript des rappels suffit pour localiser un ecart
- ecrire tout le transcript a la fin : simple, mais une coupure au tour 2 ferait perdre le tour 1 ; l'ecrire tour par tour garde ce qui a ete recu

## ce que l'assistant ia a propose

--repeat N sur run et client : N tours, que le client envoie comme N EXEC sur la meme session, chaque tour repartant de la memoire du precedent
--transcript : une ligne par rappel SENSE, ACT ou RAND avec la reponse donnee, ecrite avant le rapport de chaque tour
l'identifiant de session sur stderr, pour que stdout reste identique a celui de run
un test qui lance notre serveur et compare client et run sur trois tours, avec chaque type de rappel et un compteur en memoire
une procedure d'interoperabilite et une fiche de materiel verifie pour alade dans scripts/README.md, avec un controle date du 22 octobre

## ce que nous avons decide, et pourquoi

les options --repeat et --transcript sont retenues : la seance pourra montrer des EXEC repetes et un transcript sans autre outil
contre notre serveur, le client donne les memes sorties que run pour idler, harvester et les programmes du test ; nos identifiants, comme c1_s1, ne sont pas numeriques
aucun serveur d'un autre groupe n'a encore ete teste : ce point, les corrections avant le 18 decembre et la remise a alade restent ouverts dans cette entree
les explications hors ligne s'appuient sur D-012, D-013, D-014 et D-007 ; les repetitions de janvier ne relevent pas du code

relecture et comprehension de vincent : a completer par vincent

## ce qui nous ferait changer d'avis

un autre groupe qui demande les trames brutes : il faudrait une option qui les enregistre en plus du transcript
une divergence trouvee pendant la seance : elle sera consignee ici avec son transcript, son test et son correctif
