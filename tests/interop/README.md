# Pack d'interoperabilite PBC 1.8

27 programmes PBC et leurs resultats attendus dans `execution.json`, puis 16 cas
reseau dans `protocol.json`. Les valeurs attendues viennent de SPEC-PBC-v1.md,
notamment B.2-B.7, E.2 et K.2-K.8 ; elles ne sont pas des sorties capturees de la VM.
Les tableaux memoire ont toujours 256 cellules. Les entiers JSON doivent rester
exacts sur 64 bits : ne pas les convertir en nombres flottants JavaScript.

## Format

Chaque cas d'execution indique le fichier .pbc, la memoire initiale, le budget,
les callbacks attendus et leurs reponses, puis le RESULT attendu complet.
Les types numeriques des callbacks correspondent aux octets de K.3.
`programs/` contient les fichiers binaires directement echangeables entre groupes.

Les cas reseau precisent l'etat de connexion, la requete ou les octets bruts,
le code ERROR attendu et si le serveur doit fermer la connexion. `$session` est
remplace par l'identifiant recu, sans conversion numerique. `$unknown` devient
un identifiant ASCII valide distinct du precedent. `half_close` ferme seulement
l'envoi pour terminer une trame tronquee tout en permettant la lecture de ERROR.
Le cas `capacity` envoie des programmes distincts jusqu'a sessions_max, puis un de
plus ; si la limite annoncee depasse 256, le test demande une verification manuelle.

## Comparaison locale

Depuis la racine du projet :

```sh
cargo fmt
cargo test --test interop -- --nocapture
cargo test
cargo clippy --all-targets -- -D warnings
```

Le test compare chaque programme a la VM locale et au vrai serveur TCP local.
Le serveur local est lance automatiquement sur un port libre et arrete apres chaque cas.
Chaque EXEC distant est repete sur la meme session, avec la meme memoire initiale.
Les deux RESULT doivent etre identiques octet pour octet sur ce serveur.
Le rapport est ecrit dans `target/interop-local.json`, meme en cas de divergence
normale de protocole ou de resultat. Une erreur de fixture ou une panique peut
interrompre la production du rapport.

## Serveur d'un autre groupe

Une fois son adresse communiquee :

```sh
PALESTRE_INTEROP_ADDR=192.168.1.20:9000 \
PALESTRE_INTEROP_REPORT=target/interop-groupe-b.json \
cargo test --test interop -- --nocapture
```

Remplacer l'adresse d'exemple. Pour IPv6, utiliser `[adresse]:port`.
Le test n'ouvre pas de serveur externe : il se connecte au serveur indique.
Le client de controle encode lui-meme ses trames avec Read/Write, sans utiliser
le codec de production. Les rapports conservent les requetes et reponses en hex,
y compris READY et SESSION. La comparaison JSON ignore l'ordre des cles et les
espaces ; les valeurs et l'ordre des callbacks doivent correspondre exactement.
La comparaison exige une spec 1.8.x, mais negocie toujours proto=1. Une autre
version de specification est signalee comme non comparable, pas comme bad_proto.

Pour tester notre vrai client et les identifiants opaques imposes par un pair :

```sh
cargo test --test net_client client_preserves_opaque_session_and_accepts_another_spec_revision
```

Ce test utilise un pair controle. Les vrais essais client/serveur entre groupes
restent a faire selon la procedure de `scripts/README.md`.

## Suivi

Preparation du pack : 2026-10-26, en avance sur l'echeance du 4 decembre.
Validation locale : a renseigner apres execution des commandes ci-dessus.
Date de la seance en classe : non confirmee.
Aucun essai avec un autre groupe ni defaut corrige n'est revendique ici.

Pour chaque ecart, remplir `divergences.md` et conserver le rapport JSON, les
versions et revisions des deux projets. Ajouter un petit test qui reproduit
le defaut confirme avant le correctif. Ne pas modifier une attente pour la
faire coincider avec l'implementation sans justification dans la specification.

Affectation : decodeur, trames et schemas a Yussef ; chargeur/client a Vincent ;
execution VM et sessions serveur a Dilan ; environnement a Alade.
La participation en classe et les corrections issues de cette seance restent ouvertes.
