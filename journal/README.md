# journal des decisions

une entree par decision : journal/D-NNN-titre.md, avec l'en-tete du sujet (identifiant, date, auteur, statut, commits concernes) puis ses cinq sections
statuts possibles : proposée, adoptée, révisée, abandonnée

## numerotation

une entree par tache (carte), pas une par commit ; une tache livree en plusieurs PR complete son entree au lieu d'en ouvrir une autre (D-015)
prendre le numero qui suit le plus grand present sur main au moment d'ouvrir la PR, dans le nom du fichier comme dans le titre
si deux PR prennent le meme numero, la derniere a fusionner renumerote son entree avant la fusion
un numero peut etre reserve dans l'index avant d'ecrire l'entree ; le numero suivant se compte alors reservations comprises, sans attendre qu'un autre redacteur ait fini (D-027)
une entree part dans la meme PR que le code qu'elle explique, ou avant lui ; une entree ecrite apres le code le dit dans son contexte

## index

| id    | decision                               | auteur  | statut   | carte          | commits de main (ajout, puis retouches)         |
|-------|----------------------------------------|---------|----------|----------------|-------------------------------------------------|
| D-001 | structure du projet                    | dilan   | proposée |                | adc1156, a461bb9                                |
| D-002 | interfaces communes                    | dilan   | adoptée  |                | adc1156, a461bb9                                |
| D-003 | coeur vm                               | dilan   | proposée |                | d700bd2, a461bb9                                |
| D-004 | tour atomique                          | dilan   | proposée |                | 719445e, a461bb9                                |
| D-005 | execution locale                       | dilan   | proposée |                | 719445e, a461bb9                                |
| D-006 | sessions TCP                           | dilan   | proposée |                | b0743a5, a461bb9                                |
| D-007 | callbacks reseau                       | dilan   | proposée |                | b0743a5, 286b2f2, a461bb9                       |
| D-008 | client distant                         | dilan   | proposée | VIN-04         | df27bc4, a461bb9                                |
| D-009 | agents de demonstration                | vincent | proposée | VIN-03         | e05374a                                         |
| D-010 | sessions du client distant             | vincent | proposée | VIN-04         | f2d2834                                         |
| D-011 | match local et scripts de demonstration | vincent | proposée | demo et replay | 12dad07, 91ea6b1, 50d306f, 51e796d              |
| D-012 | fuzzing du loader et du decodeur       | vincent | proposée | VIN-06         | 5d912cb                                         |
| D-013 | fautes et validation du chargeur       | vincent | proposée | VIN-01, VIN-07 | 50d306f ; code : adc1156, 719445e               |
| D-014 | arithmetique enveloppante et decalages | vincent | proposée | VIN-02, VIN-07 | 50d306f ; code : 719445e, 1d9589f               |
| D-015 | tenue du journal des decisions         | vincent | proposée | VIN-07         | 51e796d                                         |
| D-016 | interoperabilite et soutenance         | vincent | proposée | VIN-08         | ajoutee avec VIN-08, a completer apres la seance |
| D-017 | environnement et reponses scriptees    | alade   | proposée | ALA-01, ALA-07 | e68c808, retouchee avec ALA-07 ; code : adc1156, 719445e |
| D-018 | monde et capteurs                      | alade   | proposée | ALA-02, ALA-07 | 19a293f, retouchee avec ALA-07 ; code : 12dad07 |
| D-019 | actions de l'arene                     | alade   | proposée | ALA-03, ALA-07 | 2731f4a, retouchee avec ALA-07 ; code : 12dad07 |
| D-020 | tours du match, annulation et vainqueur | alade   | proposée | ALA-04, ALA-07 | dfd49d1, retouchee avec ALA-07 ; code : 12dad07 |
| D-021 | documentation d'architecture et de reproduction | alade   | révisée  | ALA-05         | 6430eae ; code verifie : dfd49d1, puis 6430eae |
| D-022 | slides, plan de parole et repetitions  | alade   | proposée | ALA-06         | ajoutee avec ALA-06 ; code verifie : 6430eae   |
| D-023 | decodeur et table de gaz partagee      | yussef  | proposée | YUS-01, YUS-07 | 907139e (PR #22) sous le numero D-017, renumerotee ensuite |
| D-024 | trames bornees                         | yussef  | proposée | YUS-03, YUS-07 | 907139e (PR #22) sous le numero D-018, renumerotee ensuite |
| D-025 | validation des messages                | yussef  | proposée | YUS-04, YUS-07 | 907139e (PR #22) sous le numero D-019, renumerotee ensuite |
| D-026 | proprietes et invariants               | yussef  | proposée | YUS-05, YUS-07 | 907139e (PR #22) sous le numero D-020, renumerotee ensuite |
| D-027 | suivi des entrees de l'environnement et de l'arene | alade   | proposée | ALA-07         | ajoutee avec ALA-07 ; code verifie : 9cf52af   |
| D-028 | interoperabilite de l'arene et demo finale | alade   | proposée | ALA-08         | ajoutee avec ALA-08, a completer apres la seance |
| D-029 | readme du projet et sujet renomme      | dilan   | proposée |                | a remplir au commit ; revise D-021              |

D-023 a D-026 sont redigees le 26 octobre apres les implementations concernees.
Leur statut reste proposee jusqu'a la relecture d'Alade et la confirmation de
comprehension par Yussef. Aucun echange de relecture n'est atteste ici.
27 octobre, ALA-07 : ces quatre entrees, fusionnees avec la PR #22 sous les numeros D-017 a D-020, deja pris sur main par les entrees d'alade (PR #18 a #21) ; D-023 a D-026 leur sont reserves dans le meme ordre
renumerotage fait ensuite par un simple renommage des fichiers et du titre, sans changer leur contenu, leur date ni leur statut ; git log --follow retrouve 907139e
les en-tetes de D-002 a D-008 citent cbfdae8, 2e54ec4, 40f3e86, c65e028 et 142e28b : ces commits viennent de branches reecrites avant fusion et n'existent pas sur main
2e54ec4 reste seulement sur la branche dilan/vm-stack ; la derniere colonne donne les commits de main ou retrouver chaque entree, et dilan peut corriger ses en-tetes
