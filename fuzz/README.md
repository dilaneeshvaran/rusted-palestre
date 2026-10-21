# fuzzing du loader et du decodeur

deux cibles cargo-fuzz verifient l'invariant 5 : aucune suite d'octets ne fait paniquer Program::load ni decode
ce dossier a son propre workspace : le paquet principal reste sur stable et la CI ne compile pas les cibles

| cible   | entree                     | proprietes verifiees                                                                                     |
|---------|----------------------------|----------------------------------------------------------------------------------------------------------|
| loader  | octets, 98308 au plus      | pas de panique ; BadHeader seule erreur ; un fichier accepte respecte les bornes et redonne ses octets   |
| decoder | code, 65535 octets au plus | pas de panique a chaque offset ; taille 1 a 3 sans sortir du code ; BadOpcode ou Truncated ; PcOutOfRange au-dela |

## graines

fuzz/seeds/loader : valid-idler.pbc, valid-harvester.pbc, valid-max.pbc (4095 constantes et 65535 octets de code, 98307 octets),
extreme-oversize.pbc (un octet de trop), extreme-count-4096.pbc, extreme-code-len-0.pbc, extreme-code-len-65536.pbc,
invalid-version.pbc, invalid-flags.pbc et six troncatures (vide, magic, en-tete, constantes, code_len, dernier octet)

fuzz/seeds/decoder : harvester-code, every-opcode (chaque opcode avec ses operandes), invalid-opcodes,
truncated-pushi, truncated-sense et extreme-max-code (65535 octets 0x02)

tests/fuzz_seeds.rs rejoue toutes les graines avec les memes proprietes, sur stable et donc en CI
seules les graines nommees valid-* doivent se charger

## lancer le fuzzing

cargo-fuzz demande nightly et Linux : sous Windows, l'edition de liens echoue sans le runtime ASan de MSVC
(symboles __start___sancov_* et __stop___sancov_* introuvables, meme avec -s none)
les runs ci-dessous tournent dans un conteneur Docker Linux ; sous Linux ou WSL, les memes commandes tournent sans Docker

depuis la racine du depot, en PowerShell :

    docker run -d --name palestre-fuzz -v "${PWD}:/work" -w /work rust:1-bookworm sleep infinity
    docker exec -it palestre-fuzz bash

puis dans le conteneur :

    rustup toolchain install nightly --profile minimal
    cargo install cargo-fuzz --locked
    mkdir -p fuzz/corpus/loader fuzz/corpus/decoder
    cargo +nightly fuzz run loader -a --target-dir /tmp/fuzz-target fuzz/corpus/loader fuzz/seeds/loader -- -max_len=98308 -max_total_time=300 -rss_limit_mb=512 -malloc_limit_mb=16 -timeout=10 -print_final_stats=1
    cargo +nightly fuzz run decoder -a --target-dir /tmp/fuzz-target fuzz/corpus/decoder fuzz/seeds/decoder -- -max_len=65535 -max_total_time=300 -rss_limit_mb=512 -malloc_limit_mb=16 -timeout=10 -print_final_stats=1

-a garde les debug assertions, donc les debordements d'entiers paniquent ; ASan est le sanitizer par defaut sous Linux
libFuzzer ecrit ses nouvelles entrees dans fuzz/corpus et ses echecs dans fuzz/artifacts, tous deux ignores par git
arreter le conteneur ensuite avec docker rm -f palestre-fuzz

## compte rendu des runs

| champ             | valeur                                                                                                    |
|-------------------|-----------------------------------------------------------------------------------------------------------|
| date              | 2026-10-21, de 14:40:50 a 14:45:53 UTC, les deux cibles en parallele                                       |
| machine           | Windows 11, Docker Desktop (moteur 29.7.2), noyau Linux 6.18.33.2-microsoft-standard-WSL2, 12 coeurs       |
| image             | rust:1-bookworm, digest sha256:5c1a1732ac3f77635b24d397ceb67b4d9ea61de348f68c0aa54a79fd01e65c69, Debian 12.15 |
| toolchain         | rustc 1.101.0-nightly (19833af72 2026-10-20), LLVM 23.1.4, cargo-fuzz 0.13.2, libfuzzer-sys 0.4.13          |
| options           | sanitizer address, debug assertions, -rss_limit_mb=512, -malloc_limit_mb=16, -timeout=10                   |
| revision fuzzee   | main 91ea6b1 plus les cibles de cette branche, sans changement de src/                                     |

| cible   | duree | executions | par seconde | couverture (cov / ft) | corpus final  | pic memoire | resultat           |
|---------|-------|------------|-------------|-----------------------|---------------|-------------|--------------------|
| loader  | 300 s | 3 781 954  | 12 564      | 108 / 223             | 21 entrees    | 361 Mo      | aucune faille, code 0 |
| decoder | 300 s | 206 859    | 687         | 94 / 559              | 125 entrees   | 260 Mo      | aucune faille, code 0 |

aucun artefact dans fuzz/artifacts : aucune entree n'a panique, depasse 16 Mo d'allocation ou pris plus de 10 s
le decodeur va plus lentement car chaque entree est decodee a tous ses offsets, jusqu'a 65535 par entree

## si une faille apparait

1. copier le fichier de fuzz/artifacts/<cible>/ dans fuzz/seeds/<cible>/ sous un nom en crash-, jamais en valid-
2. cargo test --locked --test fuzz_seeds doit alors echouer : c'est le test de regression
3. corriger src/pbc.rs ou src/decode.rs, garder la graine, puis ajouter une ligne au compte rendu

## audit du code de production

src/pbc.rs et src/decode.rs n'ont ni unsafe (forbid(unsafe_code) sur la bibliotheque), ni unwrap, ni expect, ni panic!
chaque acces indexe suit un controle : longueur d'au moins 12 avant l'en-tete, get pour code_len et les operandes,
taille exacte du fichier verifiee avant la lecture des constantes et du code
les seules allocations suivent des tailles deja validees : 4095 constantes et 65535 octets de code au plus
les appelants bornent aussi l'entree : run lit au plus 98308 octets, le serveur rejette une trame trop longue avant d'allouer (K.2)
