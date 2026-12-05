"""Rejoue dans pokerkit 0.7.8 les mains PHH écrites par `cargo run -p xtask -- gen-phh`.

Différentiel du moteur de règles (spec § 13.5). Usage :

    python replay.py <mains.phhs> <résultats.json>

Écrit, pour chaque main et dans l'ordre du fichier, ses pots (montant, joueurs éligibles, indices
PHH à partir de 0) une fois les enchères finies, puis les tapis finaux ; ou `error` si pokerkit
refuse une action. Les actions sont appliquées une à une, sans la « réparation » de
`HandHistory.state_actions` (qui remplacerait une relance refusée par un call ou un fold).
"""

import json
import sys
import time

from pokerkit import Automation, HandHistory
from pokerkit.notation import parse_action

# Sans abattage, élimination des mains ni distribution automatiques : les pots sont lus avant.
AUTOMATIONS = (
    Automation.ANTE_POSTING,
    Automation.BET_COLLECTION,
    Automation.BLIND_OR_STRADDLE_POSTING,
    Automation.RUNOUT_COUNT_SELECTION,
    Automation.CHIPS_PULLING,
)


def settle(state):
    """Brûle les cartes et montre les mains en attente (à tapis, pokerkit montre avant le tableau)."""
    while True:
        if state.can_burn_card():
            state.burn_card('??')
        elif state.can_show_or_muck_hole_cards():
            state.show_or_muck_hole_cards(True)
        else:
            return


def free_checks(state):
    """Checks sans enjeu que pokerkit attend et que `rules` (donc le PHH) omet.

    Quand tous les autres joueurs sont couchés ou à tapis et que le dernier joueur qui peut
    miser est déjà à hauteur sans avoir parlé (BB à tapis pour au plus la SB, ou option de la BB
    après un call à tapis), pokerkit lui demande encore un check ; `rules` clôt la street
    (`decisions.md`, 2026-12-05). Rend le nombre de checks joués.
    """
    count = 0
    while (
            state.actor_index is not None
            and state.checking_or_calling_amount == 0
            and not state.can_complete_bet_or_raise_to()
    ):
        state.check_or_call()
        count += 1
    return count


def pots_of(state):
    """Pots une fois les enchères finies, joueurs éligibles en indices PHH.

    Main finie par abandons : pokerkit laisse hors du pot la mise du gagnant sur la dernière street
    (elle lui revient à la distribution). On compte, comme `rules`, la part suivie de ses mises :
    pot unique = mises des joueurs couchés + mise du gagnant plafonnée à la plus grosse d'entre
    elles (`decisions.md`, 2026-12-05).
    """
    active = [i for i in state.player_indices if state.statuses[i]]
    if len(active) == 1:
        (winner,) = active
        others = [-state.payoffs[i] for i in state.player_indices if i != winner]
        amount = sum(others) + min(-state.payoffs[winner], max(others))
        return [{'amount': amount, 'eligible': [winner]}]
    return [
        {'amount': pot.amount, 'eligible': list(pot.player_indices)}
        for pot in state.pots
    ]


def replay(hh):
    state = hh.create_state()
    checks = 0
    for action in hh.actions:
        settle(state)
        if action.startswith('d db'):
            checks += free_checks(state)
            settle(state)
        parse_action(state, action, hh.parse_value)
    settle(state)
    checks += free_checks(state)
    settle(state)
    pots = pots_of(state)
    while state.can_kill_hand():
        state.kill_hand()
    while state.can_push_chips():
        state.push_chips()
    while state.can_pull_chips():
        state.pull_chips()
    if state.status:
        raise ValueError('main inachevée')
    return {'pots': pots, 'stacks': list(state.stacks)}, checks


def main():
    source, target = sys.argv[1:]
    start = time.perf_counter()
    with open(source, 'rb') as fp:
        hands = list(HandHistory.load_all(fp, automations=AUTOMATIONS))
    results = []
    errors = 0
    checks = 0
    for hh in hands:
        try:
            result, n = replay(hh)
            results.append(result)
            checks += n
        except Exception as e:  # noqa: BLE001 : toute erreur d'une main est notée, la passe continue
            errors += 1
            results.append({'error': f'{type(e).__name__}: {e}'})
    with open(target, 'w') as fp:
        fp.write('[\n')
        fp.write(',\n'.join(json.dumps(r, separators=(',', ':')) for r in results))
        fp.write('\n]\n')
    elapsed = time.perf_counter() - start
    print(
        f'{len(hands)} mains rejouées, {errors} refusées,'
        f' {checks} checks sans enjeu ajoutés, {elapsed:.1f} s',
    )


if __name__ == '__main__':
    main()
