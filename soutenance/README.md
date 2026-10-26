# soutenance

carte ALA-06 : slides, plan de parole et repetitions pour la soutenance enregistree de 20 minutes
premiere version du 27 octobre, avant les resultats finaux : les dates sont proposees et les temps restent a mesurer en repetition
les commandes viennent de REPRODUCIBILITY.md et ont ete relancees depuis un clone propre de 6430eae

| fichier | contenu |
|---|---|
| slides.md | les 20 slides au format Marp ; chaque note d'orateur commence par l'orateur et sa duree |
| slides.pdf | l'export, pour presenter hors ligne |
| questions.md | questions par module, exercices au clavier et tirage d'une entree du journal |
| demo/ | les sorties de la demo, capturees sur 6430eae, pour le secours hors ligne |

apres chaque changement des slides, regenerer le pdf depuis la racine du depot ; il faut node et Google Chrome :

    npx --yes @marp-team/marp-cli@4.5.1 soutenance/slides.md --pdf -o soutenance/slides.pdf

## plan de parole

repartition proposee d'apres ce que chacun a construit, a confirmer par l'equipe : chacun parle entre 4:30 et 5:15

| debut | section | slides | orateur |
|---|---|---|---|
| 0:00 | ouverture : le contrat, les six invariants, qui a fait quoi | 1 a 3 | alade |
| 1:30 | architecture et frontiere Environment | 4 et 5 | dilan |
| 4:00 | un pas de vm et le gaz | 6 | dilan |
| 5:15 | sauts | 7 | yussef |
| 6:00 | tour atomique | 8 | dilan |
| 7:15 | hasard fixe et empreinte | 9 | vincent |
| 8:00 | execution distante, une connexion par thread | 10 et 11 | yussef |
| 10:30 | arene | 12 | alade |
| 12:00 | demo : rejeu du match, puis client et serveur | 13 et 14 | vincent parle, alade au clavier |
| 15:30 | tests | 15 | yussef |
| 17:00 | robustesse | 16 | vincent |
| 18:00 | decisions, limites, questions | 17 et 18 | alade |
| 19:30 | marge de 30 secondes | | |

les slides 19 et 20 sont des annexes : on ne les montre que si la demo tombe ou si le jury demande la liste des fautes

## la demo

### avant la soutenance, avec du reseau

sur la machine qui presente, depuis la racine du depot :

    cargo fetch --locked
    cargo build --locked --offline
    cargo test --locked --offline

puis couper le reseau et relancer cargo test --locked --offline : plus rien ne doit etre telecharge
garder deux terminaux ouverts a la racine du depot, avec une police agrandie

### pendant la soutenance

alade tape, vincent explique ; les commandes et leurs sorties sont sur les slides 13 et 14

1. bash scripts/replay.sh : finit par replay: ok et l'empreinte c0a465bf...c7a8
2. cargo run --locked --quiet -- match agents/idler.pbc agents/harvester.pbc | tail -n 4 : finit par winner: agent 1 et la meme empreinte
3. terminal 1 : cargo run --locked -- exec --listen 127.0.0.1:9000, puis attendre listening on 127.0.0.1:9000
4. terminal 2 : la commande diff de la slide 14 ; elle n'affiche rien
5. Ctrl+C dans le terminal 1

### secours hors ligne

exec et client n'utilisent que 127.0.0.1 : aucun reseau externe n'est necessaire
si une commande echoue, ouvrir le fichier de demo/ correspondant et passer a la slide 19 :

| etape | fichier |
|---|---|
| 1 | demo/replay.txt |
| 2 | demo/match.txt, le match complet |
| 3 et 4 | demo/run-harvester.txt et demo/client-harvester.txt, identiques ligne a ligne |
| question sur l'annulation | demo/fault.txt, avec le programme de REPRODUCIBILITY.md |

si la machine ne compile plus, presenter slides.pdf depuis une autre machine : les sorties attendues y sont deja

## contributions

chaque membre valide sa ligne avant le 22 decembre ; une contribution est verifiee quand ses commandes ou ses tests passent sur la revision de la soutenance
la colonne slides indique les slides dont chacun verifie le texte et les chiffres

| membre | ce qu'il a construit, d'apres git et le journal | materiel pour la soutenance | slides | remise | verifie sur | etat |
|---|---|---|---|---|---|---|
| dilan | structure, interfaces, chargeur, coeur de la vm, tour atomique, serveur TCP, rappels, premier client, livraison | RELEASE.md et son controle depuis un clone propre, a confirmer avec lui | 4 a 6, 8 | avant le 22/12 | | a recevoir |
| vincent | agents de demo, sessions du client, match local, demo et rejeu, fuzzing, interop | scripts/README.md, agents/README.md et le commit verifie (D-016) | 9, 13, 14, 16 | avant le 22/12 | | a recevoir |
| yussef | table de gaz, helpers, tests des trames, messages partages, proprietes, pack d'interop | tests/defense-yussef/ et ses preuves (YUS-08) | 7, 10, 11, 15 | avant le 22/12 | | a recevoir |
| alade | environnement, monde et capteurs, actions, tours et vainqueur, documentation, soutenance | ARCHITECTURE.md, REPRODUCIBILITY.md et ce dossier | 1 a 3, 12, 17, 18 | 27/10 | 6430eae | fait, a refaire sur la revision gelee |

## calendrier propose

dates a confirmer par l'equipe ; la carte court du 7 decembre au 4 janvier 18:00, et le gel est le 5 janvier (RELEASE.md)

| date | quoi | duree | qui |
|---|---|---|---|
| du 7 au 11/12 | chacun relit ses slides et sa ligne de contributions | | tous |
| semaine du 14/12 | seance MOB 1, tirage du journal, questions | 1 h 30 | tous |
| 22/12 | slides completes, materiel de chacun recu et verifie, pdf regenere | | alade |
| du 29/12 au 2/01 | seance MOB 2, tirage du journal, questions | 1 h 30 | tous |
| 3/01 | repetition chronometree et enregistree, puis 10 minutes de questions tirees au hasard | 1 h | tous |
| 4/01 avant 18:00 | corrections de la repetition reportees dans les slides | | alade |
| 5/01 | gel et controles de RELEASE.md | | dilan |

pendant les vacances, une seance peut se faire a distance : un seul ecran partage, et le clavier passe d'une personne a l'autre par Live Share ou par un commit pousse a chaque rotation

## seances MOB

c'est le format du sujet : un seul clavier, qui change de main au hasard toutes les 3 minutes, et cargo test doit etre vert a la fin
les autres guident a voix haute sans toucher le clavier ; on note le temps pour trouver le bon fichier et chaque erreur du compilateur comprise
toutes les 3 minutes, tirer le prochain au clavier, et retirer si le tirage redonne la meme personne :

    p=(alade dilan vincent yussef); echo "${p[RANDOM % 4]}"

deroulement d'une seance de 1 h 30 :
1. 10 minutes : tirer une entree du journal et la presenter comme devant le jury (questions.md)
2. trois blocs de 20 minutes : un exercice par bloc, dans une copie de travail, sans assistant ni Internet
3. 10 minutes : retablir le code, verifier cargo test --locked --offline, remplir le suivi

| seance | exercices |
|---|---|
| 1 | changer le cout de SHR, ajouter INC (questions.md), exercice 1 de yussef sur la regle de saut |
| 2 | changer la limite de TAKE (questions.md), exercices 2 et 3 de yussef : une trame, puis le code de dilan |

les exercices de yussef sont dans tests/defense-yussef/oral-et-exercices.md

## repetition chronometree

le 3 janvier, dans les conditions de la soutenance : slides.pdf en plein ecran, demo en direct sans reseau, chronometre visible
chaque orateur note son temps reel a cote du temps prevu ; une section qui depasse de plus de 30 secondes est raccourcie dans ses notes
ensuite, 10 minutes de questions tirees au hasard dans questions.md, une par personne, puis une entree du journal

## suivi

| date | seance | presents | duree | ce qui a bloque | corrige |
|---|---|---|---|---|---|
| | MOB 1 | | | | |
| | MOB 2 | | | | |
| | repetition chronometree | | | | |

| orateur | temps prevu | temps mesure | ecart |
|---|---|---|---|
| alade | 4:30 | | |
| dilan | 5:00 | | |
| vincent | 5:15 | | |
| yussef | 4:45 | | |
