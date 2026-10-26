# YUS-02 — integration memoire et controle

Les fonctions sont dans `src/vm_helpers.rs`. Elles utilisent `Fault`, des tableaux
fixes et des tranches de code ; aucun chargement de `Program` n'est necessaire.

- `load` et `store` verifient les adresses 0..=255.
- `relative_target` recoit `next_pc = pc + instruction_size`, puis ajoute le
  deplacement signe. `absolute_target` recoit directement la cible depilee.
- Les deux verifient uniquement l'octet cible : `0x43` est accepte meme dans
  l'operande d'une autre instruction.
- `push_return` et `pop_return` utilisent le tableau de 16 adresses et sa longueur.
  Le retour restitue l'adresse sauvegardee sans verifier de marqueur.

Le dispatch est branche dans `Machine::execute_memory` et
`Machine::execute_control`. Le gaz reste preleve par `run_loop` avant ces appels.
`STORE` depile l'adresse puis la valeur (pile `v addr --`). `JZ` et `JNZ` depilent
la condition et retournent `next_pc` sans valider la cible si le saut n'est pas pris.
Pour les appels, la cible est validee avant d'empiler l'adresse de retour.

## Vecteurs attendus

| Cas | Entree | Resultat |
| --- | --- | --- |
| Memoire | `store(mem, 255, -7)` puis `load(mem, 255)` | `Ok(-7)` |
| Memoire hors limites | adresse `-1` ou `256` | `OutOfBounds`, memoire intacte |
| Saut relatif | code `43 00 00 43 00 43`, next_pc `3`, d `-3` | cible `0` |
| Marqueur dans un operande | code `02 00 43 00`, cible absolue `2` | cible `2` acceptee |
| Branche ignoree | `JZ -4`, condition `-1`, next_pc `3` | prochain pc `3`, pas de `BadJump` |
| Appel et retour | meme code `02 00 43 00`, `CALL -1`, next_pc `3` | cible `2`, puis `RET` rend `3` |
| Pile d'appels pleine | 16 adresses, nouvel appel vers une cible valide | `CallStackOverflow` |
| Pile d'appels vide | `RET` | `CallStackUnderflow` |

Les tests isoles sont dans `tests/vm_helpers.rs` et dans le module de tests de
`src/vm.rs`. Les tests complets deja presents dans `tests/vm_execution.rs` couvrent
les deux formes d'appel, les bornes memoire, les cibles et le gaz. `tests/vm_turn.rs`
verifie notamment le rollback de la memoire sur faute.

Validation a lancer depuis la racine du projet :

```sh
cargo fmt
cargo test
cargo clippy --all-targets -- -D warnings
```
