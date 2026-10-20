# d-005 - execution locale

date : 2026-10-20
auteur : dilan
statut : proposée
commits concernes : cbfdae8 (LocalEnvironment, commande run et tests)

## contexte

executer un vrai fichier .pbc avant la disponibilite du match
SENSE, ACT et RAND ont besoin d'un environnement pour repondre aux demandes de la vm

## options envisagees

- attendre l'arene : aucun hote temporaire, mais la commande run reste indisponible
- fournir une case vide avec une graine fixe : execution disponible et reproductible, mais sans demonstration de match

## ce que l'assistant ia a propose

un environnement minimal d'une case vide, avec energie 1, aucun adversaire et une graine fixe a 1
charger le fichier, executer un tour et afficher mem, gas_used, fault, act et trace

## ce que nous avons decide, et pourquoi

LocalEnvironment est implemente pour verifier la chaine complete sans attendre le match
ce choix est implemente dans le perimetre demande par dilan, sans validation collective declaree
run utilise le vrai loader et le vrai decodeur, avec une memoire initialement nulle et un budget de 1000
les tests cli chargent de vrais fichiers et verifient le rapport, les fautes et la reproductibilite de RAND
ce petit environnement ne remplace pas le futur monde du match

relecture et comprehension de dilan : a verifier

## ce qui nous ferait changer d'avis

un besoin d'executer run dans un vrai monde configurable ou de partager directement l'environnement du match
