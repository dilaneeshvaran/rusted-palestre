# d-012 - fuzzing du loader et du decodeur

date : 2026-10-21
auteur : vincent
statut : proposée
commits concernes : ce commit de la branche vincent/fuzz-loader-decoder (cibles, graines, test des graines et compte rendu)

## contexte

l'invariant 5 exige qu'aucune suite d'octets ne fasse paniquer le chargeur ni le decodeur, et le sujet demande de le montrer par fuzzing
cargo-fuzz demande nightly et libFuzzer ; le poste de vincent est sous Windows avec la seule toolchain stable
sous windows-msvc, l'edition de liens echoue sans sanitizer (symboles __start___sancov_* absents) et le runtime ASan de MSVC n'est pas installe

## options envisagees

- fuzzer nativement sous Windows : ajouter le composant AddressSanitizer de Visual Studio, avec droits administrateur, sur un seul poste
- fuzzer dans un conteneur Docker Linux : image officielle rust:1-bookworm, ASan disponible d'office, depot monte dans le conteneur
- s'en tenir a des tests de proprietes sur octets aleatoires (proptest) : stable et en CI, mais sans guidage par la couverture, et la carte resterait incomplete

## ce que l'assistant ia a propose

deux cibles bornees dans fuzz/ : loader (max_len 98308, un octet de plus que le plus grand fichier valide) et decoder (max_len 65535)
pour le loader : jamais de panique, BadHeader comme seule erreur, et un fichier accepte doit etre exactement son propre encodage
pour le decodeur : chaque offset du code, comme un saut dans un operande ; taille 1 a 3 sans sortir du code, BadOpcode ou Truncated seulement, PcOutOfRange au-dela
des graines valides, tronquees et de taille extreme, nommees par categorie et versionnees dans fuzz/seeds
un test stable, tests/fuzz_seeds.rs, qui rejoue les graines avec les memes proprietes, pour qu'une faille copiee dans fuzz/seeds devienne un test de regression en CI
installer nightly et cargo-fuzz avec l'accord de vincent, puis, faute de runtime ASan sous Windows, lancer les cibles dans Docker, accord demande a nouveau
consigner la commande, la toolchain, la duree et le resultat de chaque run dans fuzz/README.md

## ce que nous avons decide, et pourquoi

les cibles, les graines et le test des graines sont implementes dans le perimetre de la carte VIN-06, sans validation collective declaree
le fuzzing tourne dans Docker Linux : c'est la piste Linux demandee par la carte, sans modifier l'installation de Visual Studio
les runs ne sont pas dans la CI : ils demandent nightly et des minutes de calcul ; la CI rejoue seulement les graines
premier run le 2026-10-21, 300 s par cible avec ASan et debug assertions : 3 781 954 executions du loader et 206 859 du decodeur, aucune faille
l'audit de src/pbc.rs et src/decode.rs ne trouve ni unsafe, ni unwrap, ni acces indexe sans controle prealable ; les allocations suivent des tailles deja validees

relecture et comprehension de vincent : a verifier

## ce qui nous ferait changer d'avis

une faille trouvee plus tard ou par un autre groupe : sa graine rejoindrait fuzz/seeds avec le correctif
un besoin de fuzzer aussi l'execution (vm, arene) : il faudrait une troisieme cible bornee en gaz
un poste Linux ou WSL disponible pour toute l'equipe : les commandes de fuzz/README.md y tourneraient sans Docker
