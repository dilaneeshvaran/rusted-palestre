---
marp: true
paginate: true
size: 16:9
style: |
  section { font-size: 26px; }
  pre { font-size: 15px; }
  table { font-size: 20px; }
---

# Palestre

Une machine virtuelle à agents déterministe, son format PBC v1, son exécuteur réseau et une arène locale

Alade, Dilan, Vincent, Yussef

<!--
Alade, 0:15
Bonjour. Nous présentons palestre : une machine virtuelle qui exécute des programmes d'agents au format PBC, un serveur qui les exécute à distance, et une petite arène pour faire jouer deux agents.
-->

---

# Le contrat : même entrée, même résultat

Même bytecode, même mémoire, même budget, mêmes réponses de l'environnement
⇒ même trace, même mémoire finale, même gaz, même faute, sur n'importe quelle machine.

| invariant | chez nous |
|---|---|
| déterminisme | aucune horloge, RAND à graine fixe |
| terminaison | chaque instruction sauf HALT coûte du gaz |
| atomicité du tour | la vm restaure la mémoire, l'arène le monde |
| isolation | 256 cellules, OutOfBounds au-delà |
| absence de panique | ni unwrap ni panic! hors des tests, fuzzing |
| coût annoncé | une seule table de gaz : gas_cost |

<!--
Alade, 0:45
Tout le projet sert une seule promesse : deux implémentations conformes donnent exactement le même résultat, jusqu'au gaz consommé.
Une unité de gaz de différence, c'est ce que l'industrie appelle un consensus bug.
Le sujet fixe six invariants. Pour chacun, on peut montrer l'endroit du code qui le garantit et le test qui le vérifie, on y revient dans la suite.
-->

---

# Qui a fait quoi

| | ce qu'il a construit | fichiers principaux |
|---|---|---|
| Dilan | structure, interfaces, chargeur, cœur de la vm, tour atomique, serveur TCP, rappels, premier client, livraison | pbc.rs, vm.rs, net/server.rs, net/callback.rs, RELEASE.md |
| Vincent | agents de démo, sessions du client, match local, démo et rejeu, fuzzing, interop | agents/, scripts/, fuzz/, net/client.rs, main.rs |
| Yussef | table de gaz, helpers, tests des trames, messages partagés, propriétés, pack d'interop | decode.rs, vm_helpers.rs, net/messages.rs, tests/invariants.rs, tests/interop/ |
| Alade | environnement, monde et capteurs, actions, tours et vainqueur, documentation, soutenance | env.rs, arena.rs, ARCHITECTURE.md, soutenance/ |

Une entrée de journal par carte : journal/README.md

<!--
Alade, 0:30
Nous sommes quatre ; chaque carte a son entrée dans le journal de décisions.
Ce tableau vient de l'historique git et du journal ; chacun le valide avant le 22 décembre.
Chacun présente la partie qu'il a construite.
-->

---

# Architecture : un paquet, une bibliothèque, une CLI

```text
fichier .pbc -> Program::load (pbc.rs)
             -> Machine::run_turn (vm.rs, vm_helpers.rs, decode.rs)
                    |  SENSE, ACT, RAND
                    v
             &mut dyn Environment (env.rs)
               - LocalEnvironment   : run et client
               - Turn (arena.rs)    : match
               - RemoteEnvironment  : exec, relaie chaque question au client (net/server.rs)
```

main.rs porte les quatre commandes : exec, run, client et match

<!--
Dilan, 1:15
Un seul paquet Cargo : la bibliothèque contient les modules, le binaire ne fait que la ligne de commande, et les tests utilisent la bibliothèque comme n'importe quel appelant.
Le fichier est chargé une fois, puis la machine exécute un tour.
Dès que le programme a besoin du monde, elle appelle un environnement. Chaque commande lui en donne un différent : une case isolée pour run, le monde de l'arène pour match, et pour exec un relais vers le client.
-->

---

# La VM ne connaît ni le monde ni le réseau

```rust
pub trait Environment {
    fn sense(&mut self, sensor: u8) -> Result<i64, EnvironmentError>;
    fn act(&mut self, kind: ActionKind, arg: i64) -> Result<bool, EnvironmentError>;
    fn rand(&mut self) -> Result<i64, EnvironmentError>;
}
```

- le même code de vm pour run, match et exec
- un rapport local et un rapport distant se comparent ligne à ligne
- le serveur n'a pas de monde : il pose les questions, le client répond
- EnvironmentError sépare une faute de tour (Fault) d'une panne de transport (Io, InvalidResponse)

<!--
Dilan, 1:15
Voici toute la frontière : trois méthodes.
La vm ne sait jamais qui répond. C'est ce qui nous permet de comparer run et client ligne à ligne, et de tester le monde sans la vm.
Une réponse peut être une faute, comme un capteur inconnu : le tour s'arrête avec un rapport. Une coupure réseau n'est pas une faute : le tour s'arrête sans rapport.
-->

---

# Un pas de VM : décoder, payer, exécuter

1. pc hors du code ⇒ PcOutOfRange
2. décoder ; opcode inconnu ⇒ BadOpcode, opérande coupée ⇒ Truncated
3. payer le gaz ; pas assez ⇒ OutOfGas, sans exécuter
4. exécuter ; une faute ici a déjà payé son gaz
5. avancer pc, sauf saut pris

```rust
let cost = gas_cost(instruction);
// gas is charged before execution, including execution faults
if self.gas_remaining < cost {
    return Err(EnvironmentError::Fault(Fault::OutOfGas));
}
self.gas_remaining -= cost;
```

Programme 71 F0 00 (GAS, TRACE, HALT) : gas_used: 3, trace: [998]

<!--
Dilan, 1:15
L'ordre de ces étapes est normatif. Le gaz est payé avant d'exécuter : sur une pile pleine sans gaz, on obtient OutOfGas et pas StackOverflow, et un test le vérifie.
GAS lit ce qui reste après son propre coût : au premier pas, 1000 moins 2, donc 998.
La table des coûts est unique, gas_cost dans decode.rs : c'est l'invariant du coût annoncé.
-->

---

# Sauts : la cible doit porter 0x43

cible = pc + taille de l'instruction + déplacement ; l'octet visé doit valoir 0x43 (JUMPDEST)

```text
00: 40 00 02   JMP +2      cible 0 + 3 + 2 = 5
03: 02 00 43   PUSHI 67    l'octet 5 vaut 0x43, au milieu de l'opérande
05: 43         JUMPDEST    le décodage reprend ici
06: 02 00 09   PUSHI 9
09: F0         TRACE
10: 00         HALT
```

tests/interop/programs/jump-into-operand.pbc : gas_used: 5, trace: [9]

<!--
Yussef, 0:45
La cible se calcule depuis l'instruction suivante, pas depuis le saut.
On ne regarde qu'un octet, celui de la cible. Ici il est dans l'opérande d'un PUSHI : c'est une destination légale, la spec le dit en A.3.
Le programme fait partie de notre pack d'interopérabilité.
-->

---

# Un tour atomique

Une faute annule le tour :
- la mémoire, par la vm : finish_turn remet la copie du début du tour
- le monde, par l'arène : un instantané avant le tour de chaque agent

Restent le gaz consommé, la trace, l'action tentée et le nom de la faute

```text
programme : écrit 42 dans mem[0], trace 7, puis l'octet 0xFF
gas_used: 9
fault: BadOpcode
act: null
trace: [7]
mem: [0, 0, 0, 0, 0, 0, 0, 0, ...]
```

<!--
Dilan, 1:15
Atomique veut dire qu'un tour en faute ne laisse rien derrière lui dans l'état.
La vm copie les 256 cellules au début du tour et les remet en cas de faute. Le monde n'appartient pas à la vm : c'est l'arène qui le restaure, décision D-004.
Ce qui reste décrit ce qui s'est passé : le gaz, la trace et l'action tentée. Ici, le 42 a disparu de la mémoire, mais la trace 7 et les 9 de gaz restent.
-->

---

# Rejouable à l'octet près

- RAND : state = state × 6364136223846793005 + 1, sur 64 bits, graine 1
- un match : un seul thread, agents par identifiant croissant, monde fixe
- la sortie du match finit par son empreinte SHA-256

```text
transcript sha256: c0a465bfe4e2f8a05c338334391b0abf00f186334dad7b428bcab507abb8c7a8
```

scripts/replay.sh joue deux fois et compare à agents/demo-match.sha256

<!--
Vincent, 0:45
Rien dans un match ne dépend de l'heure ou de la machine. Le hasard est un générateur congruentiel avec une graine fixe, et une faute ne le rembobine pas.
On calcule le SHA-256 de toute la sortie du match, sauf la ligne qui contient les chemins des fichiers.
L'empreinte attendue est versionnée : la CI et le script de rejeu la comparent.
-->

---

# Exécution distante (annexe K)

Trame : 1 octet de type, 4 octets de longueur big-endian, puis le contenu
Longueur refusée avant toute allocation : 98307 octets vers le serveur, 4194304 vers le client

```text
client  -> OPEN {"proto":1,"client":"palestre-cli"}
serveur -> READY {"proto":1,"spec":"PBC1","spec_version":"1.8.0","sessions_max":16}
client  -> SUBMIT <239 octets>
serveur -> SESSION {"session":"c1_s1","pbc_sha256":"902df4ca...","code_len":99}
client  -> EXEC {"session":"c1_s1","mem":[...],"budget":1000}
serveur -> SENSE {"k":2}
client  -> SENSED {"value":1}
           ... six SENSE pour ce tour
serveur -> RESULT {"mem":[...],"gas_used":149,"fault":null,"act":null,"trace":[]}
```

<!--
Yussef, 1:15
Ces trames ont été relevées entre notre vrai client et notre vrai serveur.
L'en-tête suffit pour refuser une trame trop longue, avant d'allouer quoi que ce soit.
La session est une chaîne opaque, renvoyée telle quelle. Le serveur ne garde aucune mémoire entre deux EXEC : elle voyage dans EXEC et revient dans RESULT.
-->

---

# Une connexion, un thread

- un thread std par connexion, pas d'async (contrainte du sujet)
- chaque connexion a sa Machine, ses sessions (16 au plus) et ses tampons
- seul un compteur atomique est partagé, pour nommer les connexions : aucun Mutex
- états Greeting, Idle, Executing : un message hors de son état est refusé
- ERROR ferme la connexion, sauf no_such_session et too_many_sessions
- une coupure pendant un rappel : pas de RESULT

<!--
Yussef, 1:15
On aurait pu partager une table de sessions sous verrou ; on a préféré que chaque connexion possède tout ce qu'elle utilise, décision D-006.
Il n'y a donc rien à synchroniser, sauf le numéro de connexion, qui est un entier atomique.
L'automate d'états dit quel message est permis à chaque moment ; tout le reste est une erreur de protocole.
-->

---

# L'arène locale (annexe E)

- grille 7×5, murs, ressources, deux agents avec 40 d'énergie
- tour t : agents vivants par identifiant croissant, instantané avant chaque tour
- faute : le monde est restauré, mais le tour coûte quand même 1 d'énergie
- mort : la charge tombe sur la case de l'agent
- fin après un tour complet ; vainqueur : plus de ressources, puis plus d'énergie, sinon match nul, jamais l'identifiant
- la boucle se teste aussi avec des tours scriptés, sans vm

<!--
Alade, 1:30
L'arène applique l'annexe E. Les capteurs et les actions sont des méthodes du monde, testées sans vm.
La boucle de match prend l'exécuteur de tour en paramètre : la vraie vm en démo, des tours scriptés dans les tests.
Avant d'écrire ces tests, j'ai cherché des bugs plausibles que la suite ne voyait pas : quatre passaient, par exemple un départage par l'énergie avant les ressources. Chacun fait maintenant échouer un test, décision D-020.
-->

---

# Démo : un match rejouable

```text
$ bash scripts/replay.sh
replay: ok, transcript sha256: c0a465bfe4e2f8a05c338334391b0abf00f186334dad7b428bcab507abb8c7a8

$ cargo run --locked --quiet -- match agents/idler.pbc agents/harvester.pbc | tail -n 4
agent 0: dead, at (0,0), energy 0, carried 0
agent 1: alive, at (2,3), energy 9, carried 14
winner: agent 1
transcript sha256: c0a465bfe4e2f8a05c338334391b0abf00f186334dad7b428bcab507abb8c7a8
```

<!--
Vincent, 1:45
Démo en direct, Alade au clavier.
Le script de rejeu joue le match deux fois et compare les empreintes, entre elles puis avec celle du dépôt.
L'idler ne fait rien et meurt au tour 40. Le harvester ramasse, mange et explore : il gagne avec 14 ressources.
-->

---

# Démo : le même tour à distance

```text
terminal 1 $ cargo run --locked -- exec --listen 127.0.0.1:9000
listening on 127.0.0.1:9000

terminal 2 $ diff <(cargo run --locked --quiet -- run agents/harvester.pbc --repeat 3 --transcript) \
                  <(cargo run --locked --quiet -- client 127.0.0.1:9000 agents/harvester.pbc --repeat 3 --transcript)
```

diff n'affiche rien : trois EXEC sur une session, les mêmes rappels, les mêmes rapports que run

<!--
Vincent, 1:45
Même programme, cette fois exécuté par notre serveur.
Le client répond aux rappels avec la même case isolée que run, donc la sortie doit être identique ligne à ligne, rappels compris.
diff n'affiche rien. Le client écrit seulement l'identifiant de session sur sa sortie d'erreur.
-->

---

# 226 tests, verts en CI

| zone | tests |
|---|---|
| chargeur, décodeur, graines du fuzzing | 14 |
| vm et environnements : cycle, instructions, tour, helpers | 81 |
| propriétés proptest des six invariants | 10 |
| arène, match, agents | 41 |
| réseau : trames, messages, serveur, client, pack d'interop | 66 |
| commandes de la CLI | 14 |

CI : fmt, clippy -D warnings, test, build
Pack d'interop : 27 programmes et 16 cas réseau, résultats attendus tirés de la spec

<!--
Yussef, 1:30
226 tests, tous verts sur la révision vérifiée.
Les tests de propriétés génèrent des programmes et des mémoires pour chaque invariant ; une campagne réussie n'est pas une preuve exhaustive.
Le pack d'interop décrit 27 exécutions et 16 cas réseau avec les résultats attendus de la spec, et non des sorties capturées : on pourra le donner aux autres groupes.
-->

---

# Aucune entrée ne fait paniquer

- ni unwrap, ni expect, ni panic! hors des tests ; #![forbid(unsafe_code)]
- fuzzing du chargeur et du décodeur, 300 s chacun le 21 octobre : 3 781 954 et 206 859 exécutions, aucune panique
- les graines du fuzzing sont rejouées à chaque CI : tests/fuzz_seeds.rs
- des tests sensibles : chaque bug injecté dans la boucle de match fait échouer un test (D-020)

<!--
Vincent, 1:00
L'invariant de non-panique ne se prouve pas en relisant : on l'a fuzzé.
cargo-fuzz demande Linux, donc les runs ont tourné dans Docker ; le compte rendu est dans fuzz/README.md.
Toute faille trouvée devient une graine, rejouée ensuite par la CI.
-->

---

# Un journal de décisions

| décision | choix | alternative écartée |
|---|---|---|
| D-004 tour atomique | la vm restaure la mémoire, l'arène le monde | tout restaurer dans la vm |
| D-006 sessions TCP | un thread par connexion, rien de partagé | table partagée sous verrou, pool fixe |
| D-011 match local | monde fixe, RAND non rembobiné sur faute | monde lu dans un fichier de carte |
| D-021, D-029 documentation | README.md devient le guide, le sujet passe en SUJET.md | garder le sujet comme README.md |

[à compléter : les trois cas d'adoption sans compréhension immédiate, une fois écrits dans le journal]

<!--
Alade, 0:50
Chaque décision a ses options, ce que l'IA a proposé, notre choix et ce qui nous ferait changer d'avis.
Nous gardons aussi les propositions refusées : par exemple, l'IA proposait de renommer le sujet en SUJET.md ; nous l'avons d'abord refusé, puis adopté avant la remise pour qu'un premier clone trouve le guide (D-029).
-->

---

# Limites et suite

- interop avec d'autres groupes : [à compléter après la séance de décembre]
- le fuzzing demande Linux ou Docker
- l'arène ne gère que deux agents
- le relevé complet sera refait sur la révision gelée du 5 janvier

Merci. Questions ?

<!--
Alade, 0:40
Ce qui reste ouvert : l'interopérabilité avec d'autres groupes, que nous compléterons après la séance, et une arène limitée à deux agents.
Toutes nos commandes sont dans REPRODUCIBILITY.md, vérifiées depuis un clone propre.
Merci, nous répondons à vos questions.
-->

---

# Annexe : si la démo tombe

Sorties capturées sur la révision 6430eae, dans soutenance/demo/ :

| fichier | contenu |
|---|---|
| match.txt | le match complet, 102 lignes |
| replay.txt | replay: ok et l'empreinte |
| run-harvester.txt | trois tours de run, rappels compris |
| client-harvester.txt | les mêmes trois tours via exec et client |
| fault.txt | le tour en faute, mémoire restaurée |

Préparation hors ligne : cargo fetch --locked, puis cargo build --locked --offline

<!--
Annexe, hors chronomètre.
Si une commande échoue pendant la démo, on montre ces fichiers.
-->

---

# Annexe : les seize fautes

| chargement | exécution |
|---|---|
| BadHeader | BadConst, BadOpcode, Truncated, PcOutOfRange, BadJump |
| | StackUnderflow, StackOverflow, CallStackOverflow, CallStackUnderflow |
| | OutOfGas, DivByZero, OutOfBounds |
| | BadSensor, BadAction, AlreadyActed |

BadHeader n'apparaît jamais dans un rapport de tour : un programme qui ne charge pas n'est pas exécuté

<!--
Annexe, hors chronomètre.
Liste fermée de B.5, chaînes exactes dans src/fault.rs.
-->
