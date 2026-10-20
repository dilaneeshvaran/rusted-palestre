# d-004 - tour atomique

date : 2026-10-20
auteur : dilan
statut : proposée
commits concernes : cbfdae8 (instantane, restauration et tests)

## contexte

une faute doit annuler les modifications memoire sans perdre le gaz consomme, la trace et l'action tentee
le monde appartient a l'environnement, pas a la vm

## options envisagees

- restaurer memoire et monde dans la vm : un seul point de restauration, mais la vm depend des regles du monde
- restaurer la memoire dans la vm et le monde chez l'appelant : modules separes, responsabilite a tester explicitement

## ce que l'assistant ia a propose

copier les 256 cellules avant la boucle et les restaurer sur faute
conserver gas_used, trace et act, puis ajouter la memoire finale ou restauree dans TurnResult
laisser la restauration du monde au coordinateur

## ce que nous avons decide, et pourquoi

la separation est implementee dans le perimetre demande par dilan pour garder la vm independante du monde
aucune validation collective n'est declaree
finish_turn restaure la memoire sur faute ou erreur de callback
une faute vm donne un rapport ; une erreur de communication remonte sans TurnResult
tests/vm_turn.rs verifie une ecriture STORE annulee, le rapport conserve et le monde restaure seulement par l'appelant
la restauration du monde et energy -= 1 meme sur faute restent au futur coordinateur du match

relecture et comprehension de dilan : a verifier

## ce qui nous ferait changer d'avis

une integration qui revele un etat oublie dans la restauration ou un rapport qui perd une information requise
