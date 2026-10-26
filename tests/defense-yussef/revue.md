# Revue croisee - gaz et etats du serveur

Date : 26 octobre 2026. Preparation YUS-08 pour Yussef ; relecteur attendu : Dilan.
Nature : lecture assistee du code et rapprochement avec la specification 1.8.0 et
les preuves de tests fournies. Ce document n'atteste pas une relecture humaine de Dilan.

## Gaz : B.2, B.3 et B.5

src/vm.rs, Machine::run_loop :
1. controle pc ;
2. decode l'instruction et son operande ;
3. lit gas_cost depuis src/decode.rs ;
4. refuse si le reliquat est inferieur au cout, sans le soustraire ;
5. soustrait le cout avant execution ;
6. avance pc, sauf branchement.

Le chemin correspond a B.2. HALT coute zero : il peut terminer avec un reliquat nul.
Une erreur de decodage ne facture pas une instruction inexistante. Une erreur
pendant l'execution garde le cout preleve. finish_turn restaure la memoire sur
erreur et calcule gas_used = budget - gas_remaining. Une faute de VM produit un
rapport ; une erreur de communication retourne une erreur sans rapport de tour.

| Controle | Test existant | Conclusion de lecture |
| --- | --- | --- |
| Decodage avant gaz | vm_core::truncated_operand_is_reported_before_gas_is_checked | Conforme au chemin lu |
| Opcode inconnu avant gaz | vm_core::unknown_opcode_is_reported_before_gas_is_checked | Conforme |
| Gaz avant pile pleine | vm_core::out_of_gas_takes_precedence_over_overflow_on_a_full_stack | Conforme |
| Cout refuse non preleve | vm_core::refused_instruction_leaves_unspent_gas_unchanged | Conforme |
| HALT apres epuisement | vm_core::halt_succeeds_after_the_last_gas_is_spent | Conforme |
| Faute d'execution facturee | vm_execution::division_and_remainder_by_zero_are_charged_before_faulting | Conforme |
| Rollback avec rapport conserve | vm_turn::real_store_is_rolled_back_while_gas_trace_and_action_survive | Conforme |

Les noms avant :: designent les fichiers de tests, pas des modules a passer tels quels a Cargo.
Exemple : cargo test --locked --offline --test vm_core truncated_operand_is_reported_before_gas_is_checked

## Serveur : K.2 a K.8

src/net/server.rs, State::permits, Connection::run/handle_request/execute et
RemoteEnvironment::exchange :

| Etat | Entree autorisee | Suite normale |
| --- | --- | --- |
| Greeting | OPEN | READY, puis Idle |
| Idle | SUBMIT binaire | SESSION, reste Idle |
| Idle | EXEC valide et session connue | Executing(None) |
| Executing(Some(SENSED)) | SENSED | La VM reprend |
| Executing(Some(ACTED)) | ACTED | La VM reprend |
| Executing(Some(DREW)) | DREW | La VM reprend |
| Execution terminee | Aucun nouvel EXEC traite pendant le tour | RESULT, puis Idle |

Executing(None) n'autorise aucun message entrant. Le serveur bloquant lit une
reponse seulement pendant exchange ; le marqueur d'attente est remplace au rappel
suivant, puis Idle est restaure apres RESULT. Il ne s'agit pas d'une boucle de
reception concurrente ni d'un support du pipelining.

read_frame controle type et longueur. handle_request verifie la syntaxe JSON
hors SUBMIT avant l'autorisation d'etat : unexpected_message concerne une trame
valide interdite, tandis qu'un JSON invalide donne bad_frame.
Pour un type interdit pendant un callback, la verification JSON est differee
jusqu'apres l'arret de la VM ; un payload invalide devient egalement bad_frame.

Les validations EXEC precedent la recherche de session. no_such_session et
too_many_sessions sont leves en Idle et keeps_open permet une requete suivante.
Les autres erreurs de protocole envoient ERROR puis ferment la connexion.
Une erreur d'entree-sortie retourne directement ; un callback interrompu ne produit
pas RESULT. Une faute d'execution renvoyee par SENSED reste une faute dans RESULT.
Chaque EXEC fournit une nouvelle memoire ; StoredSession conserve le programme,
pas une memoire implicite du tour precedent.

Tests associes :
- net::server::tests::states_permit_only_the_expected_messages (test unitaire) ;
- tests/net_server.rs : forbidden_messages_in_greeting_and_idle_close_connections ;
- each_callback_accepts_only_its_exact_reply ;
- malformed_json_fields_and_types_close_connections ;
- unknown_session_keeps_connection_open_and_existing_session_usable ;
- session_limit_keeps_all_existing_sessions_and_connection_open ;
- disconnect_during_callback_never_sends_result ;
- sessions_are_retained_but_execution_memory_is_not.

## Resultat et limites

Aucun defaut de conformite confirme sur les chemins controles. Aucun correctif
de production n'a donc ete ajoute. Les tests cites sont presents dans la sortie
WSL conservee et y passent. Le rapport d'interoperabilite local contient 70 controles
sans divergence, mais ne remplace pas les essais entre groupes.

La relecture n'est pas un audit exhaustif du serveur ou une preuve de resistance
aux clients hostiles. Le delai d'attente et le nombre global de connexions ne sont
pas bornes par cette revue ; la borne de payload ne borne pas toutes les ressources.
Les futures divergences doivent conserver le cas minimal, la regle normative et
le rapport, puis etre dirigees vers Dilan pour VM/etats ou Yussef pour decodeur,
framing et schemas. Aucun message de revue n'a ete envoye.
