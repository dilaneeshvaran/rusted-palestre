# d-006 - sessions TCP

date : 2026-10-20
auteur : dilan
statut : proposée
commits concernes : 40f3e86 (serveur et sessions), c65e028 (tampons reutilises)

## contexte

servir plusieurs connexions sans async, avec des sessions locales et les etats Greeting, Idle et Executing
une session reste chargee apres EXEC, chaque execution recoit sa propre memoire

## options envisagees

- partager une table partitionnee par connexion avec un verrou : centralisation, mais isolation a verifier et acces synchronises
- un thread std et une table par connexion : propriete simple, mais le nombre de threads suit celui des clients
- un pool fixe avec mpsc et tables locales : nombre de threads borne, mais les clients en attente dependent des connexions deja occupees

## ce que l'assistant ia a propose

regrouper socket, etat, vm, tampon et programmes dans Connection
annoncer sessions_max a 16, generer des identifiants opaques et calculer SHA-256 sur tous les octets soumis

## ce que nous avons decide, et pourquoi

la seconde option est implementee pour eviter une table partagee et ses verrous
le choix suit la proposition initiale de thread par connexion, sans validation collective declaree
serve lance les threads, Connection possede socket, Machine, sessions et tampons dans src/net/server.rs
OPEN annonce les bornes, SUBMIT valide et conserve le programme, EXEC recherche uniquement dans la table locale
READY annonce sessions_max a 16, aucune memoire ni aucun monde n'est conserve entre EXEC
seuls too_many_sessions et no_such_session laissent la connexion ouverte
les tests utilisent de vraies sockets et le binaire exec, avec HALT, executions repetees et plusieurs clients

relecture et comprehension de dilan : a verifier

## ce qui nous ferait changer d'avis

une limite imposee sur le nombre de threads ou une charge qui epuise les ressources avec trop de connexions
une nouvelle regle de partage des sessions demanderait aussi de revoir leur isolation
