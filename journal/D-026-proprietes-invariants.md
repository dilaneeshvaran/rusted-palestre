# d-026 - proprietes generees et echecs reproductibles

date : 2026-10-26
auteur : yussef (brouillon assiste, a relire)
statut : proposée
commits concernes : aucun commit cree pour ce travail ; YUS-05, Cargo.toml, Cargo.lock, tests/invariants.rs et tests/YUS-05.md
relecteur prevu : alade pour YUS-07

## contexte

Entree redigee apres YUS-05. Les tests d'exemples existent deja, tout comme le fuzzing decrit dans D-012. La suite de proprietes doit atteindre des executions utiles et verifier les six invariants, pas seulement faire rejeter des fichiers invalides.
Cette entree documente la strategie effectivement implementee ; elle ne rapporte pas une discussion d'equipe qui aurait eu lieu avant le code.

## options envisagees

- Des exemples ecrits a la main uniquement : attentes faciles a relire, mais peu de combinaisons de memoire, budget et reponses.
- Des octets uniformement arbitraires uniquement : utiles au chargeur, mais souvent rejetes avant les operations interessantes de la VM.
- Des programmes structures uniquement : execution profonde et attentes calculables, mais risque d'oublier les suites malformees.
- Combiner octets arbitraires, programmes structures et cas de frontiere : couverture plus variee, avec des generateurs et un modele de reference a maintenir.

## ce que l'assistant ia a propose

Utiliser proptest en dependance de developpement, combiner les generateurs et garder les couts attendus independants de gas_cost.
Encadrer les executions generees par un compteur de decodages pour qu'une regression sur le gaz d'une boucle echoue au lieu de bloquer la suite.
Conserver les graines reduites et transformer un defaut confirme en petit test explicite.

## ce que nous avons decide, et pourquoi

Les dix proprietes de tests/invariants.rs couvrent securite du chargeur et du decodeur, determinisme, terminaison, rollback, isolation et couts.
Les operations structurees STORE, LOAD, ADD, SENSE et RAND laissent la pile equilibree. Les reponses de l'environnement sont scriptees. Le determinisme compare rapports et callbacks avec une machine reutilisee puis neuve.
Le rollback force une modification de memoire suivie d'une trace, d'une action et d'une faute : la memoire revient a son etat initial, tandis que gaz, trace et action restent dans le rapport.
Les couts attendus viennent de B.3 et ne sont pas lus dans la table de production. Les boucles utilisent des budgets variables ; le decodeur de garde autorise budget + 1 appels, car toute instruction hors HALT coute au moins un gaz. Cette garde ne detecte pas un blocage a l'interieur d'un appel.
La configuration conserve les 256 cas par defaut, sauf variable d'environnement. WithSource("proptest-regressions") persiste les echecs dans tests/invariants.proptest-regressions. PROPTEST_RNG_SEED permet une campagne reproductible avec le meme generateur et la meme version ; le cas minimal explicite reste necessaire quand ceux-ci changent.
La sortie WSL du 26 octobre confirme les dix proprietes et les 199 tests du projet, avec Clippy sans avertissement. Ce succes n'est pas une preuve exhaustive. Aucun defaut decouvert par cette campagne n'est revendique.
Les commandes et la procedure de reduction/rejeu sont dans tests/YUS-05.md.

Relecture et comprehension de Yussef : a completer sur l'independance du modele de couts, la garde budget + 1 et la conservation des graines.
Relecture d'Alade : en attente ; la relecture technique de Dilan n'est pas attestee ici.

## ce qui nous ferait changer d'avis

Un defaut dans une famille mal couverte justifierait un generateur structure supplementaire et un test de regression minimal.
Des temps de suite trop longs pourraient conduire a separer campagne courte et campagne etendue. Les tests generes ne remplacent ni les exemples normatifs ni le fuzzing avec timeout.
