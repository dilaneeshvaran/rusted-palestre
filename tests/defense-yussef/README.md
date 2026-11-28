# YUS-08 - preparation hors ligne de Yussef

Dossier prepare le 26 octobre 2026, pour la soutenance de janvier.
La preparation documentaire est faite. La capacite a expliquer et modifier sans aide reste a verifier pendant les repetitions.

## Parcours

1. Lire revue.md : perimetre controle, regles normatives et tests associes.
2. Lire oral-et-exercices.md, puis fermer le document et expliquer les six points a voix haute.
3. Faire les exercices dans une copie de travail, sans assistant et sans Internet.
4. Faire la repetition de 25 minutes et remplir le bilan ci-dessous.
5. Remettre ce dossier a Alade avant le 22 decembre ; la remise effective n'a pas ete faite par l'assistant.

Les chemins de code et commandes partent de la racine du projet. Le dossier accompagne
tests/interop, tests/YUS-05.md et journal/D-023 a D-026.

## Materiel verifie pour Alade

La sortie WSL fournie par Yussef apres YUS-06 contient :
- cargo fmt termine avec succes ;
- cargo test : 199 tests reussis, aucun echec ;
- cargo clippy --all-targets -- -D warnings : succes sans avertissement.

Le rapport local inspecte contient 27 comparaisons VM, 27 comparaisons serveur et
16 cas de protocole, sans erreur. Chaque cas serveur rejoue deux EXEC identiques.
Le rapport est conserve dans preuves/interop-local.json ; la sortie fournie dans
preuves/validation-wsl.txt. preuves/empreintes.json identifie les sources et tests
de cette revue. Aucun nouveau passage de Cargo ni essai hors ligne n'est revendique.
Ces preuves ne couvrent pas des modifications ulterieures ni un serveur externe.

| Invariant | Verification existante |
| --- | --- |
| Securite du chargeur | loader_accepts_or_rejects_arbitrary_bytes_without_panicking |
| Determinisme | identical_inputs_replay_the_same_report_and_callbacks |
| Terminaison | generated_loops_stop_when_the_next_instruction_cannot_be_paid |
| Rollback | faults_roll_back_writes_but_keep_gas_trace_and_attempted_action |
| Isolation | stores_change_only_the_addressed_cells ; invalid_memory_indices_fault_without_modifying_memory |
| Cout annonce | straight_programs_charge_only_the_executed_instruction_costs |

Ces tests se trouvent dans tests/invariants.rs. Leurs generateurs et limites sont
expliques dans tests/YUS-05.md. Une campagne generee reussie n'est pas une preuve exhaustive.

## Verifier la disponibilite hors ligne

Dans WSL, avant la seance, depuis la racine du projet :

~~~sh
cargo fmt --check
cargo test --locked --offline
cargo clippy --locked --offline --all-targets -- -D warnings
~~~

--offline interdit les telechargements Cargo ; --locked interdit de modifier Cargo.lock.
Les tests TCP utilisent la boucle locale, qui doit rester disponible.
Si une dependance manque, reconnecter la machine et executer cargo fetch --locked,
puis refaire les trois commandes hors ligne. Si fmt ou clippy manque, installer les
composants Rust correspondants avant de se deconnecter.
Garder localement le depot, SPEC-PBC-v1.md, Cargo.lock, la toolchain WSL et le cache Cargo.
Ne pas supprimer target avant la demonstration ; le cache des dependances doit
neanmoins permettre de recompiler un fichier modifie.

Pour une demonstration courte du pack :

~~~sh
cargo test --locked --offline --test interop -- --nocapture
~~~

Le rapport courant va dans target/interop-local.json. Pour la demonstration complete
du projet, suivre scripts/README.md ; elle reste a repeter avec l'equipe.

## Deux seances a clavier tournant

Dates a fixer par l'equipe ; aucune participation n'est attestee.

Seance 1, trois tours de 10 minutes :
- Yussef au clavier : exercice de saut ; Dilan questionne ; Alade observe les preuves.
- Dilan au clavier : expliquer puis parcourir run_loop ; Yussef explique la priorite des fautes.
- Alade au clavier : lancer le pack et retrouver un callback dans le rapport ; Yussef commente.

Seance 2, trois tours de 10 minutes :
- Yussef au clavier : exercice de trame ; Vincent questionne.
- Vincent au clavier : session opaque et EXEC repete ; Yussef explique les validations.
- Un autre membre au clavier : erreur pendant un callback ; Yussef retrouve le chemin sans RESULT.

Adapter les participants disponibles et conserver la rotation. Chacun doit manipuler
le code, pas seulement regarder une demonstration de l'assistant.

## Repetition chronometree, a terminer avant le 4 janvier 2027

0-5 min : expliquer les six notions sans notes.
5-9 min : montrer le cycle de gaz et predire deux fautes avant de lancer les tests.
9-13 min : expliquer Greeting, Idle et Executing avec un callback.
13-21 min : tirer un exercice, localiser le code, modifier, tester, expliquer.
21-25 min : lancer le pack local, montrer un resultat et preciser les limites des preuves.

Reussite : aucune aide externe, prediction correcte, test sensible au changement,
retour au comportement normatif, explication claire de la modification.
En cas de depassement, noter le blocage et refaire une courte seance ciblee.

| Etape | Etat actuel | A completer apres realisation |
| --- | --- | --- |
| Revue gaz et etats | Revue documentaire assistee faite | Relecture Dilan, remarques |
| Materiel pour Alade | Prepare avec preuves locales | Date et mode de remise |
| Explication sans notes | Non observee | Date, points maitrises, hesitations |
| Modification hors ligne | Exercices prepares | Date, test choisi, resultat |
| Seance tournante 1 | A organiser | Date, roles, exercice |
| Seance tournante 2 | A organiser | Date, roles, exercice |
| Repetition chronometree | A effectuer | Date, duree, corrections |

Aucun commit ni message a un coequipier n'a ete cree pour ce dossier.
