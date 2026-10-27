# d-017 - environnement et reponses scriptees

date : 2026-10-26
auteur : alade
statut : proposée
commits concernes : branche alade/scripted-environment, carte ALA-01 (Script, tests a travers la vm, documentation du trait) ; code deja present : adc1156 et 719445e ; sur main : e68c808 (PR #18) ; retouchee avec ALA-07 sans changer la decision (D-027)
relecteur prevu : dilan pour ALA-07

## contexte

la carte ALA-01 demande les signatures de sense, act et rand pour le point d'interface du 20 octobre, les donnees de l'action tentee, une panne de transport distincte d'une faute vm, un environnement de test a reponses fixees, ses tests et des exemples pour dilan
D-002 confie l'environnement a alade, mais dilan a ecrit la plupart de ces points les 19 et 20 octobre, par delegation
cette entree est ecrite apres ce code : elle reprend la carte point par point et ne traite que ce qui manquait

deja present sur main :
- signatures : trait Environment dans src/env.rs, publiees dans D-002 (adc1156)
- action tentee : ActionKind dans src/env.rs, ActionRecord et TurnResult.act dans src/vm.rs ; la vm garde la tentative meme si le rappel echoue (adc1156, 719445e)
- panne ou faute : EnvironmentError separe Fault de Io et InvalidResponse ; finish_turn rend un rapport pour HALT ou une Fault, aucun pour Io ou InvalidResponse (adc1156, 719445e)
- tests : tests/vm_turn.rs couvre le succes et l'echec des quatre actions, les fautes et les erreurs au premier rappel ; tests/interfaces.rs et tests/local_environment.rs appellent les environnements sans la vm

manquant :
- TestEnvironment de tests/vm_turn.rs rend toujours la meme valeur et ignore le capteur et l'argument recus ; Cell de tests/agents.rs les verifie, mais seulement pour les rappels du harvester
- a travers la vm seule, aucun test ne fait echouer un rappel apres un rappel reussi ; tests/net_server.rs le fait seulement par une coupure reseau
- aucun exemple ecrit pour brancher les rappels ; dilan les a depuis branches dans la vm, le serveur et l'arene

## options envisagees

- ajouter des champs a TestEnvironment : rien de nouveau a lire, mais il ignore le capteur et l'argument, et chaque cas ajouterait un drapeau
- une file de reponses, chacune liee au rappel attendu : ordre, capteur et argument verifies par construction, mais une liste a ecrire pour chaque test
- un crate de doublures comme mockall : moins de code, mais une dependance absente de la liste du sujet
- un module tests/common partage : reutilisable, mais il faudrait reprendre les tests de dilan, et clippy signale le code mort dans chaque fichier qui n'en utilise qu'une partie

## ce que l'assistant ia a propose

verifier les six points de la carte dans le code et dans git log avant d'ecrire : les trois premiers et la plupart des tests existaient deja
un fichier tests/scripted_environment.rs : Script vide une file d'Answer (Sense, Act, Rand) et panique sur tout rappel non prevu, en nommant le rappel recu
quatre tests a travers la vraie vm, sans refaire ceux de tests/vm_turn.rs :
- les quatorze capteurs transmis avec leur numero, chaque reponse empilee puis tracee
- RAND, SENSE 3, EAT 2 puis RAND dans cet ordre, que l'action reussisse ou echoue
- une faute rendue par le second rappel : rapport avec la trace du premier, memoire restauree
- une erreur Io ou InvalidResponse rendue par le second rappel : aucun rapport, memoire restauree
le style des tests existants : octets en hexadecimal, gaz en litteraux, panic comme UnusedEnvironment dans src/vm.rs
deux lignes de documentation sur le trait Environment, et les exemples pour dilan dans cette entree plutot qu'un doctest
une copie mutee du test des capteurs, qui attend chaque fois le capteur suivant, pour verifier que Script echoue bien

## ce que nous avons decide, et pourquoi

la file de reponses est retenue : un capteur, un argument ou un ordre faux fait echouer le test au lieu de passer avec une valeur par defaut
Script reste dans son fichier : un seul fichier l'utilise, et les tests de dilan ne changent pas
chaque test verifie que la file est vide a la fin : la vm a pose tous les rappels prevus, ni plus ni moins
la copie mutee a echoue avec unexpected SENSE 0, script has Some(Sense(1, Ok(3))), puis a ete supprimee

exemples pour dilan, ecrits apres coup puisque les rappels sont deja branches :
- un monde : Turn dans src/arena.rs
- le reseau : RemoteEnvironment dans src/net/server.rs
- un enregistreur qui enveloppe un autre environnement : Recorder dans src/main.rs
- des reponses fixees : Script dans tests/scripted_environment.rs

dans un rappel : Ok pour une reponse, Ok(false) dans act pour un echec d'action normal, Err(EnvironmentError::Fault(..)) pour une faute de tour comme BadSensor, Io ou InvalidResponse quand aucune reponse n'est possible
apres le tour, l'appelant separe les deux cas :

    match machine.run_turn(&program, &mut memory, budget, &mut environment) {
        Ok(result) => {
            // result.fault vaut None ou une faute de B.5 ; sur faute la memoire est deja restauree,
            // le monde reste a restaurer par l'appelant, comme play_with dans src/arena.rs
        }
        Err(error) => {
            // Io ou InvalidResponse : aucun rapport, le tour n'a pas abouti
        }
    }

mise a jour du 27 octobre, carte ALA-07 : l'exemple renvoyait a play pour la restauration du monde ; depuis ALA-04, elle est dans play_with
depuis YUS-05 et YUS-06, tests/invariants.rs et tests/interop.rs ont chacun leur Script, mais aucun n'est une copie de celui-ci : le premier rend des valeurs en boucle et note les rappels sans verifier leur ordre, le second suit l'ordre comme ici mais lit ses reponses dans les fixtures JSON de tests/interop et rend InvalidResponse au lieu de paniquer
le signal de la derniere section n'est donc pas atteint : Script reste dans son fichier

relecture et comprehension de alade : a completer par alade, sur : pourquoi Io et InvalidResponse ne rendent aucun rapport alors qu'une Fault en rend un, et pourquoi un BadHeader rendu par un rappel devient InvalidResponse (finish_turn dans src/vm.rs) ; pourquoi Script panique au lieu de rendre une valeur par defaut ; ce que prouve la file vide a la fin de chaque test ; dire aussi si la proposition a ete adoptee sans comprehension immediate

## ce qui nous ferait changer d'avis

un test qui a besoin d'un monde qui change entre deux rappels : un modele comme Cell de tests/agents.rs convient mieux qu'une file
un second fichier de tests qui recopie Script : il faudrait le deplacer dans un module commun de tests/
une divergence de transcript avec un autre groupe : ces tests seraient les premiers a etendre, par exemple a SENSE et RAND sur une pile pleine
