# d-001 - structure du projet

date : 2026-10-19
auteur : dilan
statut : proposée
commits concernés : adc1156 (package et modules), 4097360 (ci)

## contexte

le loader, la vm et le reseau doivent pouvoir avancer separement
il faut une base qui compile avant leur implementation

## options envisagées

- un workspace avec plusieurs crates : séparation forte, plus de configuration
- un seul package avec bibliotheque et binaire : plus simple, les modules restent separes

## ce que l'assistant ia a proposé

un package rust 2021, lib.rs pour les modules et main.rs pour la cli
clap pour les arguments et une ci qui lance fmt, clippy, les tests et le build
un document separe pour les interfaces a aussi ete proposé, puis retiré a la demande de dilan

## ce que nous avons décidé, et pourquoi

la base utilise un seul package pour limiter la configuration
la bibliotheque est reutilisable par les tests et les futures commandes
dans adc1156, exec --listen et run analysaient seulement les arguments
depuis cbfdae8 et 40f3e86, ces commandes executent un tour et servent les connexions TCP
src/lib.rs expose les modules, src/main.rs porte la cli, Cargo.toml garde un package unique

le choix est implemente dans le perimetre demande par dilan, sans validation collective declaree
dilan doit encore relire cette entree et vincent revoir la base
comprehension initiale : a completer par dilan avant validation

## ce qui nous ferait changer d'avis

un besoin concret de separer les crates ou des dependances trop fortes entre modules
