# d-024 - trames bornees sur des flux Read et Write

date : 2026-10-26
auteur : yussef (brouillon assiste, a relire)
statut : proposée
commits concernes : aucun commit cree pour ce travail ; YUS-03, src/net/frame.rs et tests/net_frame.rs
relecteur prevu : alade pour YUS-07

## contexte

Entree redigee apres YUS-03. Le codec etait deja present ; le travail a surtout complete les tests de frontieres et d'erreurs.
K.2 impose un type sur un octet, une longueur big-endian sur quatre octets et un payload borne selon le sens. TCP ne preserve pas les frontieres des messages.

## options envisagees

- Une seule lecture par trame : peu de code, mais une lecture partielle est normale sur TCP ; cette option ne respecte pas le contrat.
- Lire jusqu'a la fermeture : simple pour un fichier, incompatible avec plusieurs trames et callbacks sur une connexion persistante.
- Un buffer de taille maximale par connexion : limite fixe, mais reserve jusqu'a 4 Mio meme pour de petits messages.
- Un Vec reutilisable avec verification de l'en-tete avant resize : allocation adaptee aux messages ; sa capacite peut rester elevee apres une grosse trame.

Ces options n'ont pas fait l'objet de mesures de performance.

## ce que l'assistant ia a propose

Garder le codec generique sur Read/Write et tester les interruptions, fragments, trames consecutives, coupures et limites exactes avec des flux en memoire.
Verifier qu'une longueur refusee ne provoque ni lecture du payload ni agrandissement du buffer.

## ce que nous avons decide, et pourquoi

read_frame renvoie None uniquement si la connexion se termine avant le premier octet d'une nouvelle trame. Une fin pendant l'en-tete ou le payload devient bad_frame ; les autres erreurs d'entree-sortie restent distinctes.
Le type doit etre compris entre 0x11 et 0x1D. La longueur est controlee avant resize : maximum 98307 vers le serveur, 4194304 vers le client. Le parametre limit laisse aux appelants la responsabilite de choisir le bon sens.
read_exact et write_all gerent les transferts partiels ; la premiere lecture traite explicitement Interrupted. Une ecriture qui n'avance plus remonte WriteZero.
Le codec ne parse pas JSON et n'interprete pas l'etat de session. SUBMIT reste donc un payload binaire ordinaire a ce niveau.
Les douze tests de tests/net_frame.rs passent dans la sortie WSL du 26 octobre. Ils couvrent notamment les bornes inclusives, chaque point de coupure et les erreurs propagees.

Relecture et comprehension de Yussef : a completer sur EOF entre deux trames et EOF au milieu d'une trame.
Relecture d'Alade : en attente ; aucune relecture de Vincent n'est attestee ici.

## ce qui nous ferait changer d'avis

Un passage a des connexions asynchrones demanderait une autre interface de lecture, en conservant les memes limites et frontieres.
Une pression memoire mesuree pourrait justifier de reduire les buffers apres les gros messages. Les delais d'attente et la politique de fermeture restent a definir au niveau session, pas dans ce codec.
