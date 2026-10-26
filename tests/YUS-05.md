# YUS-05 — tests de proprietes

`tests/invariants.rs` utilise proptest, uniquement en dependance de developpement.
Les tests ordinaires et les graines de fuzzing restent utiles en complement.

| Invariant | Cas generes |
| --- | --- |
| Determinisme | Meme code, memoire, budget et reponses scriptées ; comparaison du rapport et des callbacks, avec une machine reutilisee puis neuve |
| Terminaison | Boucles avec sauts arriere, operations de pile equilibrees et budgets variables |
| Atomicite | Ecriture effectivement differente de la memoire initiale, trace, action puis faute ; memoire restauree et rapport conserve |
| Isolation | Ecritures comparees a un tableau de reference, adresses 0 et 255 favorisees, indices invalides et autre memoire sur la meme machine |
| Absence de panic | Octets arbitraires pour le chargeur et le decodeur, programmes arbitraires dans la VM |
| Cout annonce | Couts attendus ecrits selon B.3, sans appeler la table de gaz de production ; refus de l'instruction non payable |

Les operations structurees sont STORE, LOAD, ADD, SENSE et RAND. Elles laissent
la pile vide pour permettre aux suivantes de s'executer. Le test de determinisme
ajoute une action, et le test de rollback force une faute apres une action tentee.
Les programmes arbitraires completent cette couverture avec des suites malformees.

Le decodeur de test appelle le vrai decodeur, mais interrompt le test au-dela de
`budget + 1` instructions. Toute instruction autre que HALT coute au moins un gaz ;
le pas supplementaire permet le HALT ou l'instruction refusee. Cette garde compte
les pas, pas le temps machine. Elle ne remplace pas un outil de fuzzing avec timeout.

## Execution

Depuis la racine du projet dans WSL :

```sh
cargo fmt
cargo test --test invariants
cargo test
cargo clippy --all-targets -- -D warnings
```

La premiere execution telecharge proptest et met a jour Cargo.lock.
Le nombre de cas par propriete suit la configuration par defaut de proptest
(256 hors variable d'environnement). Pour une campagne plus longue et repetable :

```sh
PROPTEST_CASES=1024 PROPTEST_RNG_SEED=12345 cargo test --test invariants
```

## Rejouer un echec

La persistence utilise `WithSource("proptest-regressions")` : les graines en echec
sont sauvegardees dans `tests/invariants.proptest-regressions`, puis rejouees aux
executions suivantes. Ce fichier n'est pas ignore par le depot. Le conserver
avec le code ; ne pas le supprimer pour faire repasser les tests.

1. Garder la sortie complete, notamment le nom de propriete et l'entree minimale.
2. Relancer `cargo test --test invariants nom_de_la_propriete -- --nocapture`.
3. Verifier le cas minimal contre la specification, puis l'ajouter comme petit
   test explicite dans la suite concernee avant de corriger le defaut.
4. Garder le test explicite meme si le generateur change : une graine depend de
   la version de proptest et de la structure du generateur.

Aucun cas de regression n'est invente : un test de regression de defaut sera ajoute
si cette campagne met effectivement un defaut en evidence.
