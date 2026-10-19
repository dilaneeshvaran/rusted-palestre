# d-001 - structure du projet

date : 2026-10-19
auteur : dilan
statut : proposée
commits concernés : à renseigner après relecture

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
exec --listen et run analysent les arguments et signalent que l'execution reste a faire

le code est en place, dilan doit encore le relire et vincent le revoir
comprehension initiale : a completer par dilan avant validation

## ce qui nous ferait changer d'avis

un besoin concret de separer les crates ou des dependances trop fortes entre modules
