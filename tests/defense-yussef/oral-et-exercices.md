# Oral et exercices corriges

Lire d'abord, puis fermer ce fichier pour la repetition. Les reponses servent a
se corriger apres l'essai, pas a remplacer l'explication personnelle.

## Six explications a savoir refaire

1. Decodage : decode lit code a pc et renvoie Instruction et taille. Il ne charge
   pas le fichier PBC, ne depile rien et ne preleve pas de gaz. PcOutOfRange,
   BadOpcode et Truncated sont detectes avant l'execution.
2. Endian : big-endian signifie octet de poids fort en premier. FF FE donne -2
   avec i16::from_be_bytes, mais 65534 avec u16::from_be_bytes. PUSHI utilise i16,
   PUSHC u16. La longueur d'une trame utilise u32.
3. Memoire : 256 cellules i64, indices 0 a 255. Verifier la borne avant conversion
   en usize. STORE recoit la pile v addr, avec addr au sommet : on depile donc
   l'adresse puis la valeur. Verifier deux elements avant de les retirer.
4. Sauts : relatif = pc + taille + deplacement signe. La cible doit etre dans code
   et son octet doit valoir 0x43, meme dans l'operande d'une autre instruction.
   JZ/JNZ ne valident la cible que si la branche est prise. JMPX/CALLX depilent
   une adresse absolue. CALL empile l'adresse de retour ; RET ne demande pas
   de marqueur. La pile de retours a 16 places.
5. Trames : cinq octets d'en-tete, puis exactement len octets. TCP peut fragmenter
   ou regrouper les ecritures. Refuser un type inconnu ou une longueur excessive
   avant de redimensionner le payload. EOF entre trames est propre ; EOF au milieu
   est une trame tronquee. Limites : 98307 vers serveur, 4194304 vers client.
6. Protocole : OPEN negocie proto=1. spec_version informe sur la specification.
   SUBMIT contient le PBC brut. La session est opaque. EXEC donne memoire et budget.
   SENSE/ACT/RAND attendent SENSED/ACTED/DREW. Faute de VM et erreur de protocole
   sont deux choses differentes ; seules no_such_session et too_many_sessions
   permettent de continuer apres ERROR.

## Predire avant d'executer

- Code 02 00 00 02 00, budget 1 : premier PUSHI facture 1, suivant tronque.
  Reponse : Truncated, gas_used 1, aucune trace.
- Code 43 40 FF FC, budget 8 : JUMPDEST puis JMP relatif vers 0.
  Reponse : OutOfGas, gas_used 7 ; le JMP suivant coute 2 avec seulement 1 restant.
- Code 40 00 02 02 00 43 02 00 09 F0 00 : saut vers l'offset 5, qui contient
  0x43 dans l'operande du PUSHI a l'offset 3. Reponse : trace [9], gaz 5, aucune faute.
- Pile [123, 255] avant STORE : mem[255] devient 123 ; la pile devient vide.
- Trame 11 00 01 80 04 : longueur 98308, donc bad_frame avant lecture du payload.
- ACTED recu pendant l'attente de SENSED, JSON valide : unexpected_message et fermeture.
- Session inconnue mais syntaxiquement valide : no_such_session ; un EXEC sur
  une session connue de la meme connexion doit encore fonctionner.

Les trois programmes ci-dessus sont dans tests/interop/programs.

## Exercice 1 - localiser puis changer une regle de saut (8 minutes)

Objectif : montrer qu'un test detecte une regression de cible, puis retablir la regle.
Faire cet exercice dans une copie dediee. Conserver les modifications personnelles ;
ne pas utiliser de commande de remise a zero globale.

1. Retrouver relative_target et validate_target dans src/vm_helpers.rs.
2. Predire pourquoi une cible egale a code.len() est interdite.
3. Changer temporairement le marqueur accepte de 0x43 a 0x44.
4. Lancer cargo test --locked --offline --test vm_helpers.
5. Expliquer pourquoi a_marker_inside_an_operand_is_a_valid_target et les cas
   de cibles valides echouent, puis retablir exactement 0x43.
6. Ajouter dans absolute_targets_are_bounded_and_require_a_marker les assertions :
   code [0x44], cible 0 -> BadJump ; code [0x43], cible 1 -> BadJump.
7. Relancer la suite ciblee, puis cargo fmt --check.

Correction : le marqueur est l'octet de destination, pas l'instruction qui
commence avant cet octet. code.get protege la borne sans indexation dangereuse.
La modification volontaire n'est pas une nouvelle regle du projet et ne doit pas rester.

## Exercice 2 - changer une verification de trame (8 minutes)

1. Retrouver le controle length > limit dans read_frame, src/net/frame.rs.
2. Remplacer temporairement > par >=.
3. Lancer cargo test --locked --offline --test net_frame payload_limits_are_inclusive_in_both_directions.
4. Expliquer l'echec : une taille exactement egale a la limite est valide.
5. Retablir >, relancer tous les tests net_frame.
6. Expliquer pourquoi deplacer resize avant ce controle serait une regression,
   meme si l'erreur finale restait bad_frame.

Correction : le refus porte sur limit + 1 ; la validation precede l'allocation
du payload. L'en-tete suffit a refuser une taille annoncee excessive.
Pour montrer le transfert partiel, retrouver ensuite
partial_and_interrupted_writes_emit_complete_consecutive_frames.

## Exercice 3 - code relu de Dilan (4 minutes)

Sans modifier le code, retrouver run_loop puis State::permits.
Predire le resultat d'un PUSH sans gaz sur une pile pleine, puis expliquer quel
changement d'ordre ferait echouer le test correspondant.
Retrouver le chemin qui garde la connexion ouverte apres no_such_session.
Enfin montrer pourquoi une coupure pendant SENSED ne doit pas envoyer RESULT.

Correction : OutOfGas precede StackOverflow ; l'instruction refusee ne coute rien.
La session inconnue est detectee avant Executing et keeps_open autorise la suite.
La coupure remonte via environment.error et execute retourne avant send_json RESULT.

## Autoevaluation sans notes

Pour chaque exercice, noter la duree, le fichier trouve, la prediction, le resultat
du test et l'explication du correctif. Une compilation reussie seule ne suffit pas :
savoir dire quelle exigence le test defend et pourquoi la modification fautive la viole.
Apres retour au code conforme, lancer cargo test --locked --offline puis Clippy.
Ces exercices sont prepares, pas encore effectues par Yussef.
