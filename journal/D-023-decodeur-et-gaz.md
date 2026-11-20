# d-023 - decodeur independant et table de gaz partagee

date : 2026-10-26
auteur : yussef (brouillon assiste, a relire)
statut : proposée
commits concernes : aucun commit cree pour ce travail ; YUS-01, src/decode.rs, src/vm.rs et tests/decode.rs
relecteur prevu : alade pour YUS-07

## contexte

Cette entree est redigee apres l'implementation de YUS-01. Elle ne prouve pas une publication des signatures au checkpoint du 20 octobre.
Le decodeur doit fonctionner sur des octets litteraux, sans chargeur ni etat de VM. B.2 impose de decoder avant de verifier le gaz ; B.3 definit operandes et couts.
Le code existant couvrait deja les opcodes. Le travail YUS-01 a notamment expose la table de gaz dans le module decodeur et renforce les tests, sans reecrire l'ensemble du decodeur.

## options envisagees

- Decoder depuis Program : acces direct aux constantes, mais couplage au chargeur et risque de verifier BadConst trop tot.
- Predecoder tout le programme : execution potentiellement plus rapide, mais representation plus lourde et traitement special des sauts vers un octet 0x43 situe dans un operande.
- Decoder depuis une tranche et un pc : aucune allocation, tests independants ; les operandes sont relus a chaque passage dans une boucle.
- Dupliquer les couts dans la VM et le decodeur : pratique localement, mais deux tables de production peuvent diverger.

Ces alternatives sont analysees ici ; aucun benchmark ni prototype comparatif n'a ete realise.

## ce que l'assistant ia a propose

Conserver Instruction et decode(code: &[u8], pc: usize) -> Result<(Instruction, usize), Fault>, rendre gas_cost(Instruction) -> u16 public et l'importer dans la VM.
Completer les tests avec tous les opcodes, les immediats signes, les coupures d'operandes et les offsets invalides.

## ce que nous avons decide, et pourquoi

Le code actuel utilise cette separation. decode renvoie PcOutOfRange avant de lire, BadOpcode pour un octet inconnu et Truncated pour un operande incomplet.
PUSHI et les deplacements sont des i16 big-endian ; PUSHC utilise u16 ; SENSE et ACT gardent un u8. Les valeurs de constantes, capteurs, actions et cibles restent a verifier pendant l'execution, apres la facturation prevue.
La taille retournee evite de la recalculer dans la VM. gas_cost est l'unique table de production ; les valeurs attendues des tests restent independantes pour detecter une erreur dans cette table.
tests/decode.rs couvre les 41 instructions en cinq tests. La sortie WSL fournie le 26 octobre confirme leur succes, ainsi que les 199 tests du projet et Clippy sans avertissement.

Relecture et comprehension de Yussef : a completer, notamment sur la priorite Truncated/OutOfGas et sur un saut dans un operande.
Relecture d'Alade : en attente. Le statut ne vaut pas adoption par l'equipe.

## ce qui nous ferait changer d'avis

Un profilage montrant que le decodage domine le temps d'execution pourrait justifier un cache, a condition de conserver le decodage a n'importe quel offset et les memes priorites de fautes.
Un changement normatif des opcodes ou des couts imposerait de reviser ensemble Instruction, decode, gas_cost et les attentes des tests.
