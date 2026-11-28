# d-022 - slides, plan de parole et repetitions

date : 2026-10-27
auteur : alade
statut : proposée
commits concernes : branche alade/soutenance, carte ALA-06 (dossier soutenance/ : slides, plan de parole, demo et secours, questions, calendrier des repetitions) ; aucun code modifie, commit de code verifie : 6430eae ; entree a completer apres les repetitions

## contexte

la carte ALA-06 demande de preparer l'equipe a la soutenance enregistree de 20 minutes : un plan qui couvre l'architecture, l'execution deterministe, la demo, les tests et les decisions, des slides completes le 22 decembre, les contributions verifiees de chacun, la repartition de la parole et de la demo avec un secours hors ligne, deux seances de live coding avec un clavier qui tourne toutes les 3 minutes, des questions sur chaque module et sur une entree du journal tiree au hasard, puis une repetition chronometree avant le 4 janvier
la carte commence le 7 decembre et conseille de faire le plan et le plan de parole avant les captures et les resultats finaux : cette entree est ecrite le 27 octobre, sur main apres la fusion de YUS-01 a YUS-08 et d'ALA-05

deja present :
- le sujet decrit l'epreuve : tirage d'une decision du journal, chapeau de questions en cinq categories, MOB programming avec un clavier qui tourne au hasard toutes les 3 minutes et cargo test vert a la fin
- tests/defense-yussef/ (YUS-08) : six explications, des predictions et trois exercices corriges sur le decodeur, les trames, le protocole et le code de dilan, deux seances par tours de 10 minutes et une repetition individuelle de 25 minutes ; dossier a remettre a alade avant le 22 decembre
- D-016 et scripts/README.md : vincent remet son materiel verifie avant le 22 decembre ; RELEASE.md : cache cargo hors ligne et gel du 5 janvier
- ARCHITECTURE.md et REPRODUCIBILITY.md : les commandes verifiees et la table ou trouver chaque regle

manquant :
- ni slides, ni plan de parole de groupe, ni deroule de demo avec un secours hors ligne
- aucun suivi des contributions des quatre membres
- les seances de yussef tournent toutes les 10 minutes et non toutes les 3, et ne couvrent que son perimetre
- aucune question sur le chargeur, le coeur de la vm, l'environnement, l'arene, la concurrence du serveur, le client, la cli ou le fuzzing
- aucune procedure pour tirer une entree du journal, alors que D-017 a D-020 existaient en double depuis la fusion des cartes de yussef (ses entrees sont depuis renumerotees D-023 a D-026)

## options envisagees

- slides en Markdown Marp dans le depot, exportees en pdf : relues dans une PR, modifiables par tous, visibles dans l'historique git, mais il faut node et un navigateur pour l'export
- un deck fait avec l'outil Slides de claude.ai, telechargeable en pptx ou en pdf : mise en page soignee, mais hors du depot et difficile a relire
- un fichier PowerPoint dans le depot : familier sous Windows, mais binaire, sans diff dans la PR
- pour le secours de la demo : des sorties capturees dans le depot, une video enregistree, ou seulement la demo en direct
- pour les seances : reprendre les tours de 10 minutes de yussef, ou le format du sujet, avec une rotation au hasard toutes les 3 minutes
- pour la collision du journal : renumeroter les entrees de yussef dans cette branche, ou le lui signaler

## ce que l'assistant ia a propose

verifier ce qui existait avant d'ecrire : le materiel de yussef et de vincent, RELEASE.md et le format d'epreuve du sujet
signaler deux problemes trouves en chemin : la collision D-017 a D-020, reglee depuis par le renumerotage des entrees de yussef en D-023 a D-026, et la documentation d'ALA-05 depassee par les cartes de yussef, mise a jour dans un commit a part
trois formats de slides, avec Marp recommande ; alade l'a retenu
20 slides : 18 pour 19 minutes 30 de parole, et deux annexes ; chaque note d'orateur commence par l'orateur et sa duree
une repartition de la parole d'apres ce que chacun a construit selon git log, et non selon les cartes annoncees : pbc.rs, par exemple, n'a ete modifie que par dilan
alade au clavier pendant la demo que presente vincent, avec comme secours les sorties capturees dans soutenance/demo/ et le pdf des slides
des questions par module avec l'endroit ou regarder, sans recopier celles de yussef, et trois exercices au clavier lances pour de vrai sur un clone propre pour connaitre les tests touches
des tirages au sort en bash pour le journal et pour le clavier
marquer a completer ce qui ne peut pas etre invente : les trois cas d'adoption sans comprehension immediate, les resultats de l'interop externe et les dates des seances

## ce que nous avons decide, et pourquoi

le dossier soutenance/ reunit les slides Marp et leur pdf, le plan de parole, la demo et le calendrier dans README.md, les questions dans questions.md et les sorties de secours dans demo/
la rotation suit le format du sujet, au hasard toutes les 3 minutes, et reprend les exercices de yussef au lieu de les recopier
la repartition donne a chacun entre 4:30 et 5:15 ; elle reste une proposition jusqu'a la validation de chaque membre, avant le 22 decembre
chaque commande, sortie, nom de fichier ou de test cite a ete verifie sur 6430eae ; les trois exercices ont donne 6, 5 et 1 echecs, notes dans questions.md
la collision du journal est signalee a yussef : selon D-015, c'est la derniere PR fusionnee qui renumerote, et ses fichiers ne sont pas modifies ici

relecture et comprehension de alade : a completer par alade

## ce qui nous ferait changer d'avis

une repetition qui depasse 20 minutes : couper d'abord dans les sections qui depassent leur temps
un membre qui ne peut pas presenter sa partie : la confier a celui qui a relu ses slides
un format impose par l'ecole, par exemple un pptx : exporter depuis Marp plutot que tout refaire
