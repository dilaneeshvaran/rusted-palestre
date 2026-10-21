# d-013 - fautes et validation du chargeur

date : 2026-10-21
auteur : vincent
statut : proposée
commits concernes : adc1156 (Fault et Program), 719445e (Program::load et tests/pbc.rs), 5d912cb (fuzzing, D-012)

## contexte

D-002 confie les fautes et le chargeur a vincent (carte VIN-01) ; dilan les a ecrits les 19 et 20 octobre
D-002 fixe les seize noms de B.5 et la signature de Program::load, mais aucune entree n'expliquait la validation elle-meme
cette entree est ecrite apres le code : elle consigne les choix tels qu'ils sont dans src/fault.rs et src/pbc.rs, et les options sont celles examinees en la redigeant

## options envisagees

- une erreur de chargement detaillee, distincte de Fault : messages plus precis, mais A.2 ne connait que BadHeader et B.5 reste close a seize chaines
- Fault comme enum avec as_str plutot que des chaines libres : le nom exact est garanti a la compilation, au prix d'une table a tenir a jour
- lire le fichier en flux et allouer au fil de la lecture : un seul passage, mais un fichier qui ment sur ses tailles ferait allouer avant d'etre rejete
- valider toutes les tailles puis allouer : quelques controles de plus, aucune allocation tant que le fichier n'est pas complet et exact
- verifier les cibles de saut au chargement : rejet plus tot, mais A.3 l'exclut, la cible se juge a l'execution, octet par octet

## ce que l'assistant ia a propose

la proposition faite a dilan pendant l'implementation n'a pas ete consignee ; dilan peut la completer ici
pendant VIN-01, l'assistant de vincent a verifie les huit points de la carte dans le code et les tests, sans rien changer
pendant VIN-06, il a propose de fuzzer le chargeur, d'auditer chaque acces indexe et de rejouer les graines en CI (D-012)

## ce que nous avons decide, et pourquoi

Fault reste un enum Copy de seize variantes ; as_str donne la chaine exacte de B.5, reprise par Display et par les messages reseau
BadHeader n'existe qu'au chargement : recu dans un rappel, la vm le traite comme une reponse invalide (D-007)
Program::load verifie dans l'ordre la longueur minimale, magic, version, flags, const_count <= 4095, code_len de 1 a 65535 puis la taille exacte
toute violation rend BadHeader ; aucune allocation avant ces controles, puis 4095 constantes et 65535 octets de code au plus
le chargeur ne lit pas le code : opcodes, operandes et cibles de saut restent a l'execution (A.3) ; tests/pbc.rs le montre avec un opcode invalide
tests/pbc.rs couvre chaque point de troncature, les champs invalides et l'octet en trop ; le fuzzing de D-012 n'a trouve aucune faille

relecture et comprehension de vincent : a completer par vincent

## ce qui nous ferait changer d'avis

un besoin de diagnostic plus fin, par exemple pour un assembleur : une erreur detaillee interne, convertie en BadHeader a la frontiere
une version 2 du format avec des sections : il faudrait plusieurs passes, toujours bornees avant allocation
une divergence avec un autre groupe sur un fichier limite, par exemple const_count 4095 ou code_len 65535
