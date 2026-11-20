# d-025 - messages partages et validation aux frontieres

date : 2026-10-26
auteur : yussef (brouillon assiste, a relire)
statut : proposée
commits concernes : aucun commit cree pour ce travail ; YUS-04, src/net/messages.rs, src/net/callback.rs, src/net/client.rs, src/net/server.rs et tests/net_messages.rs
relecteur prevu : alade

## contexte

Entree redigee apres YUS-04. Des structures et validations privees au client ont ete deplacees vers messages pour rendre le contrat utilisable par les deux pairs.
K.3, K.4 et K.8 distinguent la forme JSON, les valeurs autorisees et les messages permis dans chaque etat. D-007 traite deja des callbacks et de leur allocation ; cette entree ne remplace pas cette decision.

## options envisagees

- Des objets serde_json::Value partout : souples, mais chaque consommateur doit verifier les memes champs et types.
- Des structures privees dupliquees dans client et serveur : peu de dependances communes, mais risque de validations differentes.
- Un seul type possede pour lire et ecrire chaque message : interface uniforme, au prix de copies pour serialiser une memoire ou un identifiant deja disponibles.
- Des structures partagees, avec formes empruntees en sortie et possedees en entree : moins de copies, mais davantage de types a maintenir.

## ce que l'assistant ia a propose

Centraliser les structures et les methodes validate, faire utiliser Open::validate au serveur et ExecRequest au client.
Conserver le parseur de callbacks existant et exposer parse_reply et Reply depuis messages, plutot que remplacer son fonctionnement sans allocation par une deserialisation plus generale.
Ajouter des fixtures JSON litterales et des tests des valeurs invalides.

## ce que nous avons decide, et pourquoi

Le code actuel partage les schemas, sans confondre deserialisation et validation semantique.
Exec conserve budget sous forme Number jusqu'a validate : une valeur numerique hors domaine produit bad_budget. La memoire doit contenir 256 i64. Une session est une chaine opaque de 1 a 64 caracteres ASCII alphanumeriques, tiret ou underscore ; aucune conversion numerique n'est faite.
SENSED accepte une valeur ou une faute d'execution, jamais les deux ; BadHeader appartient au chargeur et est refuse comme faute de capteur. Les noms de fautes et MOVE/TAKE/DROP/EAT sont preserves.
SUBMIT reste constitue des octets .pbc, sans JSON ni base64. proto negocie le transport ; spec_version renseigne la version de specification et ne remplace pas cette negociation.
Les etats autorisant chaque message restent dans le serveur. ErrorCode indique que no_such_session et too_many_sessions gardent la connexion ouverte ; les autres erreurs du protocole la ferment.
Les seize tests de tests/net_messages.rs passent dans la sortie WSL du 26 octobre. Les tests du client, du serveur et du pack YUS-06 completent la verification des echanges.

Relecture et comprehension de Yussef : a completer sur bad_frame/bad_budget, SENSED et proto/spec_version.
Relecture d'Alade : en attente.

## ce qui nous ferait changer d'avis

Une nouvelle version du transport pourrait necessiter des schemas par version. Une evolution des messages doit etre confrontee aux fixtures des deux pairs avant de supprimer ou renommer un champ.
Une simplification des types ne serait retenue qu'apres verification des copies et de la contrainte d'allocation des callbacks de D-007.
