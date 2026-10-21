# agents de demonstration

deux programmes .pbc pour le match de demonstration, charges tels quels par le loader de l'annexe A
tests/agents.rs charge ces fichiers avec le vrai loader, verifie par decodage les sauts et les ACT du harvester,
l'execute dans un environnement scripte et lance palestre run sur chacun

| fichier       | taille     | constantes | code      | role                              |
|---------------|------------|------------|-----------|-----------------------------------|
| idler.pbc     | 13 octets  | 0          | 1 octet   | agent inerte                      |
| harvester.pbc | 239 octets | 16         | 99 octets | agent qui recolte, mange, explore |

    cargo run --locked -- run agents/idler.pbc
    cargo run --locked -- run agents/harvester.pbc

run repond energie 1, rien de porte et tous les voisins bloques
les deux agents finissent donc le tour sans action, avec un gaz de 0 pour idler et 149 pour harvester

## match de demonstration

    cargo run --locked -- match agents/idler.pbc agents/harvester.pbc

le monde de 7x5 est fixe (journal/D-011) : l'idler meurt au tour 40 et le harvester gagne avec 14 ressources portees et 9 d'energie
la derniere ligne doit donner l'empreinte enregistree dans agents/demo-match.sha256 ; scripts/README.md decrit la demo et le rejeu

## idler

    adr  octets    gaz  instruction
      0  00          0  HALT

chaque tour s'arrete aussitot : gaz 0, aucun rappel, aucune action, memoire intacte
son energie ne baisse que du decrement de tour (E.2), jusqu'a sa mort

## harvester

### un tour

1. energie <= 10 et ressources portees : EAT 1
2. ressource sur la case : TAKE
3. voisin libre portant une ressource : MOVE vers lui
4. sinon MOVE vers le premier voisin libre, en partant du cap et en tournant dans le sens horaire
5. aucun voisin libre : fin du tour sans action

un voisin est libre s'il n'est ni bloque (SENSE 8) ni occupe par un agent vivant (SENSE 13)
le cap est garde dans mem[0] d'un tour a l'autre : 0 (nord) avec une memoire initiale nulle, reecrit seulement lors d'un MOVE
aucune autre cellule de la memoire n'est utilisee

### choix de la direction

step recoit un masque de quatre bits dans l'ordre de MOVE : bit 0 nord, 1 est, 2 sud, 3 ouest
il le tourne pour que le bit 0 soit la direction du cap : rot = ((m | m << 4) >> (cap & 3)) & 15
le bit j de rot correspond alors a la direction (cap + j) & 3
PUSHCX lit constants[rot], l'indice du premier bit a 1 de rot : c'est le premier voisin dans le sens horaire
si rot vaut 0, step retire le masque et revient ; le second CALL essaie alors tous les voisins libres

constantes : [0, 0, 1, 0, 2, 0, 1, 0, 3, 0, 1, 0, 2, 0, 1, 0], l'entree 0 n'est jamais lue

### listing

un decalage de saut part de l'instruction suivante (B.4) : JNZ +11 en 6 vise 6 + 3 + 11 = 20

    adr  octets    gaz  instruction              commentaire
      0  60 02       8  SENSE 2                  energie
      2  02 00 0A    1  PUSHI 10
      5  22          2  GT                       energie > 10 ?
      6  42 00 0B    2  JNZ +11 -> 20 harvest    assez d'energie : ne mange pas
      9  60 03       8  SENSE 3                  ressources portees
     11  41 00 06    2  JZ +6 -> 20 harvest      rien a manger
     14  02 00 01    1  PUSHI 1
     17  61 03      12  ACT 3                    EAT 1
     19  00          0  HALT
    harvest:
     20  43          1  JUMPDEST
     21  60 04       8  SENSE 4                  ressource sur la case
     23  41 00 06    2  JZ +6 -> 32 seek         case vide
     26  02 00 00    1  PUSHI 0                  argument ignore
     29  61 01      12  ACT 1                    TAKE
     31  00          0  HALT
    seek:
     32  43          1  JUMPDEST
     33  60 08       8  SENSE 8                  voisins bloques (bord ou mur)
     35  60 0D       8  SENSE 13                 voisins occupes par un agent vivant
     37  25          2  OR
     38  29          2  BNOT
     39  02 00 0F    1  PUSHI 15
     42  24          2  AND                      libres = ~(bloques | occupes) & 15
     43  04          1  DUP
     44  60 09       8  SENSE 9                  voisins portant une ressource
     46  24          2  AND                      cibles = libres & ressources
     47  50 00 04    6  CALL +4 -> 54 step       vers une cible si possible
     50  50 00 01    6  CALL +1 -> 54 step       sinon vers une case libre
     53  00          0  HALT                     encercle : aucune action
    step:
     54  43          1  JUMPDEST                 ( masque -- ) revient si vide
     55  04          1  DUP
     56  02 00 04    1  PUSHI 4
     59  27          3  SHL
     60  25          2  OR                       masque | masque << 4
     61  02 00 00    1  PUSHI 0
     64  30          4  LOAD                     cap = mem[0]
     65  02 00 03    1  PUSHI 3
     68  24          2  AND
     69  28          6  SHR
     70  02 00 0F    1  PUSHI 15
     73  24          2  AND                      bit j : direction (cap + j) & 3
     74  04          1  DUP
     75  41 00 12    2  JZ +18 -> 96 none        aucune direction
     78  08          2  PUSHCX                   j = constants[masque tourne]
     79  02 00 00    1  PUSHI 0
     82  30          4  LOAD                     cap
     83  10          2  ADD
     84  02 00 03    1  PUSHI 3
     87  24          2  AND                      direction = (cap + j) & 3
     88  04          1  DUP
     89  02 00 00    1  PUSHI 0
     92  31          5  STORE                    mem[0] = direction
     93  61 00      12  ACT 0                    MOVE direction
     95  00          0  HALT
    none:
     96  43          1  JUMPDEST
     97  03          1  POP                      masque vide
     98  51          4  RET

les cibles 20, 32, 54 et 96 portent un JUMPDEST en debut d'instruction, et aucun saut n'est calcule (ni JMPX ni CALLX)
chaque ACT (17, 29, 93) est suivi d'un HALT : le tour s'arrete juste apres l'action, donc au plus un ACT par tour

### rappels et gaz

l'ordre des rappels est celui que tout serveur conforme doit emettre (K.5)

| situation                                     | rappels dans l'ordre                                       | gaz |
|-----------------------------------------------|------------------------------------------------------------|-----|
| energie <= 10, ressources portees             | SENSE 2, SENSE 3, ACT EAT 1                                | 36  |
| energie > 10, ressource sur la case           | SENSE 2, SENSE 4, ACT TAKE 0                               | 37  |
| energie <= 10, rien de porte, ressource ici   | SENSE 2, SENSE 3, SENSE 4, ACT TAKE 0                      | 47  |
| energie > 10, voisin libre avec ressource     | SENSE 2, SENSE 4, SENSE 8, SENSE 13, SENSE 9, ACT MOVE d   | 124 |
| energie > 10, voisins libres sans ressource   | SENSE 2, SENSE 4, SENSE 8, SENSE 13, SENSE 9, ACT MOVE d   | 164 |
| energie > 10, aucun voisin libre              | SENSE 2, SENSE 4, SENSE 8, SENSE 13, SENSE 9               | 139 |

sans ressource portee, une energie <= 10 ajoute SENSE 3 apres SENSE 2 et 10 de gaz aux trois derniers cas
le pire tour coute donc 174, loin du budget usuel de 1000
