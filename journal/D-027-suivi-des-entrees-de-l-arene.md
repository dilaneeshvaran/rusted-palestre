# d-027 - suivi des entrees de l'environnement et de l'arene

date : 2026-10-27
auteur : alade
statut : proposée
commits concernes : branche alade/arena-decisions, carte ALA-07 (D-017 a D-020 relues contre le code, index, numeros reserves) ; aucun code modifie, code verifie : 9cf52af ; le commit de main sera reporte dans l'index apres fusion
relecteur prevu : dilan

## contexte

la carte ALA-07 demande des entrees pour la frontiere Environment, la mise en place de l'arene, puis l'instantane, les effets des actions et la fin du match, ecrites avant ou avec ALA-01, ALA-02 et ALA-04
chacune suit l'en-tete et les cinq sections du sujet, donne au moins deux options, dit honnetement ce que alade a compris, et porte un nom de fichier unique, choisi sans attendre qu'un autre redacteur ait fini
elle est terminee quand au moins trois entrees sont relues et conformes a l'arene livree
la carte commence le 19 octobre : cette entree est ecrite le 27 octobre, apres la fusion d'ALA-01 a ALA-05, pendant la relecture d'ALA-06 (PR #24)

deja present :
- une entree par livrable, ecrite avec sa carte : D-017 pour la frontiere Environment, avec D-002 (e68c808, PR #18) ; D-018 pour le monde et les capteurs (19a293f, PR #19), le choix du monde de depart restant dans D-011 ; D-019 pour les actions (2731f4a, PR #20) ; D-020 pour l'instantane par agent, la fin du match et le vainqueur (dfd49d1, PR #21)
- chaque entree est dans le commit du code qu'elle explique, git log --follow le montre
- l'en-tete du sujet, les cinq sections, et quatre ou cinq options par entree

manquant :
- aucune relecture : les quatre sont au statut proposée, sans relecteur nomme
- la ligne relecture et comprehension de alade est vide dans les quatre
- l'index ne donne pas leurs commits de main, et les en-tetes annoncent encore une fusion a venir
- D-017 a D-020 existent en double depuis la PR #22 ; D-022 l'a signale a yussef, sans renumerotage pour l'instant
- D-017 renvoie a play pour la restauration du monde, qui est dans play_with depuis ALA-04
- le signal de D-017, un second fichier de tests qui recopie Script, est a verifier : tests/invariants.rs et tests/interop.rs ont chacun un Script depuis YUS-05 et YUS-06

## options envisagees

- ecrire trois nouvelles entrees, une par livrable : la carte suivie a la lettre, mais ces decisions sont deja dans D-017 a D-020, ecrites avec leur code ; des doublons dates du 27 octobre affaibliraient l'anteriorite que le jury verifie dans git log
- retoucher les quatre entrees sans changer leurs decisions, et ouvrir une entree pour la carte, comme D-015 pour VIN-07
- pour la collision, renommer les fichiers de yussef dans cette branche : la collision disparait tout de suite, mais on modifie le travail d'un coequipier sans lui, contre D-015 et D-022
- reserver D-023 a D-026 dans l'index : rien ne change chez yussef, mais le doublon reste visible jusqu'a son renommage
- attendre sa PR : rien a faire, mais la prochaine entree d'alade peut retomber sur le numero que yussef prendra
- pour la comprehension : laisser l'assistant la rediger d'apres le code, complet mais ce ne serait pas la comprehension de alade, ou ne poser que les questions precises, comme dans les entrees de yussef
- pour les commits de main : seulement dans l'index, comme D-015 le fait pour les entrees des autres, ou aussi dans les en-tetes, puisque ces entrees sont celles d'alade

## ce que l'assistant ia a propose

verifier chaque affirmation de D-017 a D-020 dans le code de 9cf52af avant d'ecrire :
- World::sense, World::act, World::winner et play_with dans src/arena.rs, avec les signatures citees
- 21 tests dans le module de tests de src/arena.rs, soit les 9, 7 et 5 annonces par D-018, D-019 et D-020, et les 4 tests de tests/scripted_environment.rs
- a_fault_does_not_rewind_the_rand_stream dans tests/arena.rs, match_rolls_back_a_faulting_agent_until_both_die_in_a_draw dans tests/cli.rs
- Recorder et run_turns dans src/main.rs, RemoteEnvironment dans src/net/server.rs, la borne 13 dans src/vm.rs, et finish_turn, qui ne rend aucun rapport pour Io et InvalidResponse
- l'empreinte c0a465bf...c7a8 de agents/demo-match.sha256
- depuis ALA-04, seul a9883c3 (YUS-04) a touche ces fichiers, pour la validation d'OPEN dans src/net/server.rs : rien ne change dans l'arene
chercher d'abord une entree a part pour la mise en place de l'arene : le monde de depart est choisi dans D-011, et D-018 liste Setup, World et Agent comme deja presents
ne pas reecrire les decisions : commit de main et relecteur dans chaque en-tete, play_with dans l'exemple de D-017, et une ligne de mise a jour datee pour les deux Script, qui ne sont pas des copies
trois options pour la collision, avec la reservation recommandee ; alade l'a retenue
remplacer chaque a completer par les questions a expliquer, et demander si la proposition a ete adoptee sans comprehension immediate, sans ecrire les reponses ; alade l'a retenu
lancer fmt, clippy, les tests et le rejeu pour verifier que rien d'autre ne bouge

## ce que nous avons decide, et pourquoi

les quatre entrees existantes restent celles de la carte : elles sont ecrites avec leur code, et une nouvelle entree par livrable ne dirait rien de plus
elles sont retouchees sans changer leurs decisions : commit de main et relecteur dans l'en-tete, pointeur play_with dans D-017, ligne de mise a jour datee pour Script
le signal de D-017 n'est pas atteint : le Script de tests/invariants.rs rend des valeurs en boucle sans verifier l'ordre, celui de tests/interop.rs lit des fixtures JSON et rend InvalidResponse ; un module commun devrait couvrir trois comportements differents
la reservation est retenue : D-023 a D-026 dans l'index, dans l'ordre des entrees de yussef, et cette entree prend D-027 ; personne n'attend personne, et les fichiers de yussef ne changent pas, comme D-015 et D-022 l'avaient decide
la regle de numerotation de journal/README.md dit maintenant qu'un numero reserve compte comme pris
les lignes de comprehension posent les questions sans y repondre : alade les remplit avant la relecture de dilan, et le statut passe a adoptée apres cette relecture
chaque nom cite dans les lignes modifiees a ete cherche dans le depot ; aucun fichier de code ne change

relecture et comprehension de alade : a completer par alade, sur : pourquoi une reservation evite la collision sans attendre yussef ; ce que la ligne de mise a jour de D-017 change, et ce qu'elle laisse ; dire aussi si la proposition a ete adoptee sans comprehension immediate

## ce qui nous ferait changer d'avis

dilan juge en relecture qu'un livrable n'a pas d'entree a lui, par exemple la frontiere Environment, dont seule D-002 donne des options, et seulement sur les erreurs : il faudrait une entree a part, datee du jour et marquee ecrite apres le code
une PR qui prend un numero reserve : la reservation a la main ne suffirait plus, il faudrait produire l'index depuis git log, comme le prevoyait D-015
yussef qui prefere garder ses numeros : ce seraient les entrees d'alade a renumeroter, avec les renvois de ARCHITECTURE.md, des slides et de D-019 et D-020
une regle de E.2 a E.5 lue autrement a l'interop : D-019 ou D-020 passerait a révisée, et le nouveau choix aurait sa propre entree
