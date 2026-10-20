# d-003 - coeur vm

date : 2026-10-19
auteur : dilan
statut : proposée
commits concernes : 2e54ec4 (coeur et journal), cbfdae8 (raccordement au decodeur)

## contexte

tester la boucle avant la disponibilite du decodeur, avec piles fixes et trace bornee
le gaz doit etre preleve apres decodage et avant execution, y compris avant une faute d'operation

## options envisagees

- attendre le decodeur : moins de raccordement, travail bloque
- fournir une fonction de decodage : tests independants, integration restante

ces deux options doivent respecter le meme ordre de prelevement du gaz
prelever apres l'operation changerait la faute observable et ne serait pas conforme

## ce que l'assistant ia a propose

piles fixes, trace reservee au budget et decodeur fourni en parametre
run_loop verifie le pc, decode et valide les operandes, preleve le gaz, execute puis avance le pc

## ce que nous avons decide, et pourquoi

choix implemente pour tester le coeur independamment, sans validation collective declaree
Machine garde 64 valeurs et 16 adresses dans des tableaux, avec reset au debut du tour
gas_cost centralise les couts, gas_used vaut budget moins gas_remaining
une instruction refusee ne coute rien, une faute pendant l'execution garde le cout deja preleve
GAS lit le restant apres ses 2 unites, HALT coute 0 et termine meme sans gaz restant
TRACE coute 1, donc une capacite egale au budget suffit sans agrandir le Vec dans la boucle

depuis cbfdae8, run_turn appelle le vrai decodeur ; run_turn_with_decoder reste disponible
tests/vm_core.rs couvre l'ordre des fautes, GAS a 998 et les couts refuses ou factures
le test interne de src/vm.rs verifie la stabilite du stockage de trace
comprehension de dilan : a verifier lors de la relecture

## ce qui nous ferait changer d'avis

une integration qui rend le decodeur fourni inutile ou un budget qui ne borne plus la trace
l'ordre de prelevement reste impose par la specification, meme si la structure de la boucle change
