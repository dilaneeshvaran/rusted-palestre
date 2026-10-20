# d-006 - sessions TCP

date : 2026-10-20
auteur : dilan
statut : proposée
commits concernes : a renseigner apres relecture

## contexte

servir plusieurs connexions sans async, avec des sessions locales et les etats Greeting, Idle et Executing
une session reste chargee apres EXEC, chaque execution recoit sa propre memoire

## options envisagees

- partager une table de sessions avec un verrou : centralisation, mais isolation des connexions a verifier manuellement
- un thread std et une table par connexion : propriete simple, mais le nombre de threads suit celui des clients

## ce que l'assistant ia a propose

regrouper socket, etat, vm, tampon et programmes dans Connection
annoncer sessions_max a 16, generer des identifiants opaques et calculer SHA-256 sur tous les octets soumis

## ce que nous avons decide, et pourquoi

la seconde option est implementee pour eviter une table partagee et ses verrous
OPEN annonce les bornes, SUBMIT valide et conserve le programme, EXEC recherche uniquement dans la table locale
seuls too_many_sessions et no_such_session laissent la connexion ouverte
les tests utilisent de vraies sockets et le binaire exec, avec HALT, executions repetees et plusieurs clients

relecture et comprehension de dilan : a verifier

## ce qui nous ferait changer d'avis

une limite imposee sur le nombre de threads ou une nouvelle regle de partage des sessions
