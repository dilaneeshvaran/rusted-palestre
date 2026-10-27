# arene : conformite a l'annexe E et interoperabilite

un serveur ne detient aucun monde (K) : le pack de ce dossier compare la vm et le protocole, jamais l'arene
cette fiche couvre l'arene, src/arena.rs : chaque regle de l'annexe E avec l'exemple qui la verifie, nos lectures a comparer avec les autres groupes, des matchs de reference et la marche a suivre en cas d'ecart
tous les tests cites passent avec cargo test ; ceux du module de src/arena.rs se lancent seuls avec cargo test --lib arena::tests

## regles et tests

(src) : module de tests de src/arena.rs

| regle | exemple verifie | test |
|---|---|---|
| E.2 tours a partir de 1, agents dans l'ordre croissant d'identifiant | trois tours scriptes : chaque tour voit son numero et son identifiant | turns_start_at_one_and_follow_identifier_order_until_turns_max (src) |
| E.2, etape 2 : pile, pile d'appels, pc et gaz remis a zero a chaque tour | deux tours sur la meme machine | machine_resets_each_turn_and_preserves_the_supplied_memory (tests/vm_core.rs) |
| E.2, etape 4 : sur faute, monde restaure ; gaz, trace et action tentee gardes | TAKE ou MOVE puis POP sur une pile vide ; une faute apres chacune des quatre actions | a_fault_restores_the_world_but_keeps_the_report_and_the_turn_decrement (tests/arena.rs), a_fault_leaves_the_world_as_an_idle_turn_would_but_keeps_the_attempted_action (src), match_rolls_back_a_faulting_agent_until_both_die_in_a_draw (tests/cli.rs) |
| E.2, etape 4, et E.4 : un second ACT leve AlreadyActed, la premiere action est annulee mais rapportee | TAKE puis DROP, avec le programme second-action-charged du pack | a_second_act_undoes_the_first_action_in_the_world_but_not_in_the_report (tests/arena.rs) |
| E.2, etape 5 : decrement d'energie meme apres une faute | 20 d'energie, 19 apres le tour en faute | a_fault_restores_the_world_but_keeps_the_report_and_the_turn_decrement (tests/arena.rs) |
| E.2, etape 6 : energie <= 0, mort et charge deposee sur la case courante | sur la nouvelle case apres un MOVE, sur l'ancienne si une faute l'annule | death_drops_carried_resources_on_the_current_cell (tests/arena.rs), death_drops_the_load_on_the_cell_where_the_turn_ends_even_after_a_fault (src) |
| E.3 capteurs 0 a 13 de l'agent qui joue | grille 4x3 au tour 1 : SENSE 10 rend 3 pour 4 colonnes | sensors_describe_the_acting_agent_and_its_neighbourhood (tests/arena.rs), position_and_grid_limits_reach_the_corners_of_the_smallest_and_largest_grids, energy_carried_cell_and_identifier_belong_to_the_acting_agent, turn_sensors_give_the_turn_being_played_and_the_last_one (src) |
| E.3 SENSE 7 : distance de Manhattan a vol d'oiseau, -1 si l'autre est mort | a travers une colonne de murs, entre coins opposes de 256x256 | distance_ignores_walls_and_is_minus_one_once_the_other_agent_is_dead (src) |
| E.3 SENSE 8 : le bord et les murs, jamais un agent | coins, grille d'une colonne, case muree des quatre cotes | blocked_mask_counts_the_border_and_walls_but_not_agents (src) |
| E.3 SENSE 9 : presence et non quantite, 0 hors de la grille | la case de l'agent compte dans SENSE 4, pas dans SENSE 9 | resource_mask_shows_presence_around_the_agent_but_not_under_it (src) |
| E.3 SENSE 13 : agents vivants seulement | voisin vivant, mort, ou en diagonale | agent_mask_sees_only_living_neighbours (src) |
| E.3 (SENSE 8 \| SENSE 13) & (1 << dir) == 0 predit un MOVE reussi | chaque placement des deux agents sur 3x3 avec un mur central, vivants ou morts | blocked_and_agent_masks_predict_every_move (src) |
| E.3 autre capteur : BadSensor | 14 a 255 | answers_repeat_for_the_same_world_and_unknown_sensors_are_bad_sensor (src) |
| E.3 et E.4 : un agent mort ne compte plus | l'agent 0 meurt au tour 1 ; dans le meme tour, SENSE 7 rend -1, SENSE 13 l'ignore et MOVE passe sur sa case | a_dead_agent_is_neither_counted_nor_blocking_for_the_rest_of_the_turn (tests/arena.rs), failed_moves_change_nothing_and_only_a_living_agent_blocks (src) |
| E.4 MOVE : echec hors de la grille, sur un mur, sur un agent vivant ou hors des directions 0 a 3 ; reussite a 1 d'energie de plus | directions 4, -1, i64::MIN et i64::MAX | moves_fail_outside_the_grid_into_walls_onto_living_agents_and_for_bad_directions (tests/arena.rs), a_move_changes_only_the_position_and_one_energy (src) |
| E.4 TAKE : min(case, 5), argument ignore | cases a 0, 3, 5 et 7 | take_picks_up_at_most_five_resources_whatever_its_argument (src) |
| E.4 DROP et EAT : min(arg, carried), echec si arg < 0, eat_rate 10 | 4 portes, arguments de i64::MIN a i64::MAX ; DROP 3 sans rien porter reussit | drop_and_eat_are_bounded_by_what_is_carried_and_fail_on_a_negative_quantity, eat_converts_with_the_given_rate_and_saturates (src), take_drop_and_eat_respect_their_limits, the_shared_callback_program_reads_the_world_and_drops_nothing_with_success (tests/arena.rs) |
| E.4 un echec d'action n'est pas une faute | EAT -1 et MOVE 4 rendent Ok(false) | the_turn_uses_the_match_eat_rate_and_answers_a_failed_action_with_false (src) |
| E.4 une seule action par tour, meme echouee | un second ACT apres un echec | second_action_is_rejected_even_after_a_failed_action_and_without_an_argument (tests/vm_turn.rs) |
| E.5 fin a turns_max, ou des qu'il reste au plus un vivant, apres le tour complet | une mort au tour 1 : l'autre agent joue quand meme, et aucun tour 2 | the_round_of_a_death_is_played_to_the_end_and_is_the_last_one (src), turns_max_ends_the_match_and_identifiers_never_break_a_tie (tests/arena.rs) |
| E.5 departage par carried, puis energy, sinon nul ; l'identifiant ne decide jamais | six paires, puis les memes avec les agents echanges | carried_then_energy_decide_the_winner_and_swapping_the_agents_swaps_it (src), the_winner_carries_the_most_then_has_the_most_energy (tests/arena.rs) |
| E.5 deux programmes identiques au meme parcours font match nul | deux idler | turns_max_ends_the_match_and_identifiers_never_break_a_tie (tests/arena.rs) |
| memes entrees, meme match | le match de demonstration joue deux fois, compare en entier | demo_match_replays_identically_and_the_harvester_wins (tests/arena.rs), match_prints_the_setup_and_winner_and_replays_with_the_same_digest (tests/cli.rs), scripts/replay.sh |

## nos lectures, a comparer en seance

ces points suivent la spec, mais un autre groupe peut les lire autrement :
- TAKE sur une case vide reussit (ok=1) : E.4 ne lui donne aucun cas d'echec (D-011, D-019)
- DROP et EAT reussissent sans rien changer quand rien n'est porte et que arg >= 0 : seul arg < 0 echoue
- une faute ne rembobine pas le flux RAND : l'agent suivant tire la valeur d'apres (D-011, D-020)
- un second ACT leve AlreadyActed : le rapport garde la premiere action et son ok, et le monde l'annule avec le reste du tour (E.2)
- deux agents morts se departagent par l'energie, qui vaut -1 si leur dernier tour etait un MOVE reussi (D-011)
- un agent qui meurt apres une faute depose sa charge sur la case d'avant la faute (D-020)
- l'annexe E ne fixe ni le monde de depart ni le generateur de RAND : un match complet ne se compare qu'avec le meme monde et des agents sans RAND, comme idler et harvester

## matchs de reference

le monde de demonstration, Setup::demo (REPRODUCIBILITY.md) : grille de 7x5, murs en (3,1), (3,2) et (3,3), ressources 4 en (5,1), 3 en (1,2), 6 en (5,3) et 5 en (1,4), agents en (0,0) et (6,4) avec 40 d'energie, turns_max 500, gas_budget 1000, eat_rate 10, graine 1
ce sont les sorties de notre arene, a comparer, pas des attentes tirees de la spec ; seules les morts des idler au tour 40 se retrouvent a la main : 40 d'energie, 1 de moins par tour

| match | fin | agent 0 | agent 1 | winner |
|---|---|---|---|---|
| idler, harvester | tour 40 | mort en (0,0), energie 0, charge 0 | vivant en (2,3), energie 9, charge 14 | agent 1 |
| harvester, idler | tour 40 | vivant en (5,0), energie 9, charge 14 | mort en (6,4), energie 0, charge 0 | agent 0 |
| harvester, harvester | tour 54 | vivant en (0,2), energie 12, charge 5 | mort en (4,0), energie 0, charge 0 | agent 0 |
| idler, idler | tour 40 | mort en (0,0), energie 0, charge 0 | mort en (6,4), energie 0, charge 0 | null (draw) |

chaque ligne vient de :

    cargo run --locked --quiet -- match agents/harvester.pbc agents/harvester.pbc

avec les fichiers dans l'ordre du tableau ; chaque match, joue deux fois, a donne deux sorties identiques

## en seance

1. avant : cargo test --locked passe sur la revision apportee ; noter son commit
2. avec chaque groupe qui a une arene : reprendre les lectures une par une, puis les matchs de reference s'il peut construire le meme monde
3. un ecart : une fiche dans divergences.md, avec la regle de l'annexe E en cause, l'attendu et l'observe
4. s'il vient de nous : un test minimal dans tests/arena.rs ou dans le module de src/arena.rs, qui echoue avant le correctif ; s'il vient d'une lecture de la spec, D-019 ou D-020 passe a révisée, avec une nouvelle entree
5. ne jamais changer une attente sans la phrase de la spec qui la justifie

## suivi

verification locale : 2026-10-27, commit 18fdaa7, 228 tests ; aucun ecart connu entre l'arene et l'annexe E (D-028)
seance en classe : decembre, date non confirmee ; aucun essai d'arene avec un autre groupe, ni ecart constate, a ce jour
