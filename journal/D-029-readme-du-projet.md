# d-029 - readme du projet et sujet renomme

date : 2026-11-28
auteur : dilan
statut : proposée
commits concernes : a remplir au commit ; revise D-021

## contexte

le projet sera remis en zip sur l'intranet, puis ouvert par des personnes qui le clonent pour la premiere fois
README.md etait le sujet du professeur : la page d'accueil ne disait pas comment installer, compiler, lancer et tester
les commandes existaient deja, mais dans REPRODUCIBILITY.md et scripts/README.md, qu'il faut savoir ouvrir
D-021 gardait le sujet comme README.md, et prevoyait de changer d'avis si un lecteur attendait un README du projet

## options envisagees

- garder D-021 : le sujet reste README.md, intact ; mais la premiere page ouverte ne sert pas a lancer le projet
- remplacer README.md par un guide court et renommer le sujet en SUJET.md, octet pour octet : le guide est en premier, le sujet est conserve et le renvoi de SPEC-PBC-v1.md vers SUJET.md fonctionne enfin ; mais le fichier du professeur change de nom
- remplacer README.md et supprimer le texte du sujet : plus simple, mais le sujet ne reste que dans l'historique git

## ce que l'assistant ia a propose

avant de modifier, l'assistant a signale que D-021 et la slide du journal disaient le contraire, et a demande quoi faire
il a recommande de garder le sujet en SUJET.md sans le modifier, de passer D-021 en révisée et de corriger la slide
il a ecrit le README a partir des commandes deja verifiees, en anglais, sans contenu en plus des commandes utiles, puis a relance chaque commande citee

## ce que nous avons decide, et pourquoi

README.md devient un guide court : prerequis, clone et build, les quatre commandes, tests et controles de la ci, demo et replay, liens vers la documentation detaillee
SUJET.md est une copie exacte de l'ancien README.md : le sujet est conserve, et SPEC-PBC-v1.md le nomme deja ainsi
D-021 passe en révisée ; la slide de synthese du journal est mise a jour, le pdf est a regenerer
comprehension de dilan : a confirmer par dilan

## ce qui nous ferait changer d'avis

une consigne du professeur demandant de garder son sujet sous le nom README.md : il suffirait d'inverser les deux fichiers
un README qui grossit au point de recopier REPRODUCIBILITY.md : il faudrait revenir aux liens
une commande du README qui change avant le gel : la relancer et corriger le README dans le meme commit
