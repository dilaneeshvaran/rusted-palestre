# d-015 - tenue du journal des decisions

date : 2026-10-21
auteur : vincent
statut : proposée
commits concernes : branche vincent/decision-records, PR de la carte VIN-07 ; le commit de main sera reporte dans l'index apres fusion

## contexte

la carte VIN-07 demande des entrees pour les fautes et le chargeur, l'arithmetique et le client, au format du sujet, avec des identifiants uniques
deux entrees manquaient (VIN-01, VIN-02) : le code avait ete ecrit par dilan avant toute entree de vincent
apres les fusions par squash ou rebase, plusieurs entrees citaient des commits qui n'existent pas sur main
la carte des scripts n'avait d'entree que pour le match, et vincent demande une entree par tache, pas une par commit

## options envisagees

- une entree par commit : trace fine, mais le journal se remplit de details et une meme decision se retrouve dispersee
- une entree par tache : une decision lisible par carte, completee quand la tache s'etend sur plusieurs PR
- reecrire les en-tetes des entrees de dilan pour corriger leurs commits : references justes, mais on change le texte d'un coequipier sans lui
- un index qui donne les commits de main de chaque entree : rien a reecrire chez les autres, mais une table de plus a tenir a jour

## ce que l'assistant ia a propose

ecrire D-013 et D-014 en disant qu'elles arrivent apres le code, sans antidater et sans inventer la comprehension de vincent
completer D-011 avec les scripts, pour qu'une carte livree en deux PR garde une seule entree
pointer D-009 a D-012 vers les commits de main et ajouter journal/README.md, avec l'index et la regle de numerotation
signaler a dilan, sans modifier ses entrees, que D-002 a D-008 citent des commits absents de main

## ce que nous avons decide, et pourquoi

une entree par tache, dans la meme PR que le code ou avant lui ; une tache livree en plusieurs PR complete son entree au lieu d'en ouvrir une autre
le numero suit le plus grand present sur main a l'ouverture de la PR ; en cas de collision, la derniere PR fusionnee renumerote son entree
l'index donne les commits de main de chaque entree ; les en-tetes de dilan restent a corriger par lui
D-013 et D-014 restent marquees comme ecrites apres le code ; la ligne de comprehension de vincent est a completer par lui

relecture et comprehension de vincent : a completer par vincent

## ce qui nous ferait changer d'avis

une tache qui recouvre plusieurs decisions independantes : il faudrait une entree par decision, comme le demande le sujet
un index qui diverge des fichiers : il faudrait le produire depuis git log plutot que le tenir a la main
