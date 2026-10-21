# d-009 - agents de demonstration

date : 2026-10-21
auteur : vincent
statut : proposée
commits concernes : aa59ae2 (agents, listing et tests), puis verification statique des sauts et des ACT sur la meme branche

## contexte

le match de demonstration du niveau minimal oppose deux agents fournis en bytecode .pbc
RELEASE.md attend agents/idler.pbc et agents/harvester.pbc, encore absents
le depot n'a pas encore d'assembleur : les octets et les decalages de saut doivent etre produits autrement

## options envisagees

- ecrire les octets et versionner les .pbc avec un listing commente : rien a ajouter au code, mais les decalages se recalculent si le programme change
- attendre l'assembleur et generer les .pbc depuis une source texte : decalages calcules automatiquement, mais l'assembleur est un bonus pas commence et le match reste bloque
- pour choisir une direction : une boucle de quatre essais avec LOAD et STORE, ou une rotation du masque suivie d'une table du premier bit lue par PUSHCX

## ce que l'assistant ia a propose

idler reduit a un seul HALT : gaz 0, aucun rappel, aucune action
harvester en quatre regles : manger une ressource a 10 d'energie ou moins, prendre la ressource de la case, aller vers un voisin libre qui porte une ressource, sinon suivre un cap garde dans mem[0] et tourner dans le sens horaire quand il est bloque
un sous-programme step appele deux fois par CALL, d'abord avec les voisins libres qui portent une ressource, puis avec tous les voisins libres
la rotation (m | m << 4) >> cap et une table de 16 constantes plutot qu'une boucle : moins de sauts a calculer et un cout borne
les octets ont ete produits par un petit assembleur temporaire de l'assistant, hors du depot, qui calcule les decalages et verifie que chaque cible est un JUMPDEST
des tests sur les vrais fichiers : rappels et gaz de chaque branche, modele rust compare sur tous les voisinages, capteurs extremes, commande run

## ce que nous avons decide, et pourquoi

les deux fichiers sont versionnes dans agents/ avec leur listing dans agents/README.md, sans attendre l'assembleur
ce choix est implemente dans le perimetre de la carte VIN-03, sans validation collective declaree
.gitattributes marque les .pbc comme binaires pour que git ne touche jamais a leurs octets 0x0A sous windows
le seuil de 10 et le cap initial au nord sont arbitraires : l'arene n'existe pas encore pour les regler
la table evite toute boucle : un tour coute au plus 174 de gaz, sous le budget usuel de 1000
tests/agents.rs charge les fichiers versionnes : un changement de comportement ou de gaz doit mettre a jour les tests, et le listing a la main
un test decode aussi le harvester avec le vrai decodeur : chaque saut vise un JUMPDEST en debut d'instruction et chaque ACT est suivi d'un HALT
ce test a ete ajoute apres relecture de la checklist de la carte VIN-03, qui demandait une verification explicite des sauts et des ACT

relecture et comprehension de vincent : a verifier

## ce qui nous ferait changer d'avis

l'arrivee de l'assembleur : les agents devraient alors etre regeneres depuis une source texte versionnee
des regles d'arene (energie initiale, eat_rate) qui rendent le seuil de 10 inadapte pendant un match
une divergence de rappels ou de gaz sur ces fichiers avec la machine d'un autre groupe
