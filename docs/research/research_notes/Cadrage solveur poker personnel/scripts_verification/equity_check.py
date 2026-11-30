"""Exact preflop all-in enumeration AA vs KK (three suit configurations) + 5-card category sanity check.

Pure Python, no dependencies. Used only to produce reference test vectors for the research notes.
"""
import itertools
import sys

STRAIGHT = [-1] * 8192
TOPN = {n: [0] * 8192 for n in (1, 2, 3, 5)}
for m in range(8192):
    best = -1
    for hi in range(12, 3, -1):
        need = 0x1F << (hi - 4)
        if m & need == need:
            best = hi
            break
    if best == -1 and (m & 0b1000000001111) == 0b1000000001111:
        best = 3  # wheel, five-high
    STRAIGHT[m] = best
    bits = [r for r in range(12, -1, -1) if m >> r & 1]
    for n in (1, 2, 3, 5):
        v = 0
        for r in bits[:n]:
            v |= 1 << r
        TOPN[n][m] = v

TOP1, TOP2, TOP3, TOP5 = TOPN[1], TOPN[2], TOPN[3], TOPN[5]


def evaluate(cards):
    """cards: iterable of (rank 0..12, suit 0..3), 5 to 7 cards. Returns comparable tuple."""
    cnt = [0] * 13
    sm = [0, 0, 0, 0]
    sc = [0, 0, 0, 0]
    rm = 0
    for r, s in cards:
        cnt[r] += 1
        sm[s] |= 1 << r
        sc[s] += 1
        rm |= 1 << r
    for s in range(4):
        if sc[s] >= 5:
            st = STRAIGHT[sm[s]]
            if st >= 0:
                return (8, st)
            flush = (5, TOP5[sm[s]])
            break
    else:
        flush = None
    quads = trips = -1
    pairs = []
    for r in range(12, -1, -1):
        c = cnt[r]
        if c == 4:
            quads = r
        elif c == 3:
            if trips < 0:
                trips = r
            else:
                pairs.append(r)  # second trips counts as a pair for full house
        elif c == 2:
            pairs.append(r)
    if quads >= 0:
        return (7, quads, TOP1[rm & ~(1 << quads)])
    if trips >= 0 and pairs:
        return (6, trips, max(pairs))
    if flush:
        return flush
    st = STRAIGHT[rm]
    if st >= 0:
        return (4, st)
    if trips >= 0:
        return (3, trips, TOP2[rm & ~(1 << trips)])
    if len(pairs) >= 2:
        pairs.sort(reverse=True)
        hp, lp = pairs[0], pairs[1]
        return (2, hp, lp, TOP1[rm & ~(1 << hp) & ~(1 << lp)])
    if len(pairs) == 1:
        p = pairs[0]
        return (1, p, TOP3[rm & ~(1 << p)])
    return (0, TOP5[rm])


def five_card_counts():
    deck = [(r, s) for r in range(13) for s in range(4)]
    counts = [0] * 9
    royal = 0
    for hand in itertools.combinations(deck, 5):
        v = evaluate(hand)
        counts[v[0]] += 1
        if v[0] == 8 and v[1] == 12:
            royal += 1
    return counts, royal


def matchup(h1, h2):
    deck = [(r, s) for r in range(13) for s in range(4)]
    dead = set(h1) | set(h2)
    rest = [c for c in deck if c not in dead]
    w = t = l = 0
    for board in itertools.combinations(rest, 5):
        a = evaluate(h1 + board)
        b = evaluate(h2 + board)
        if a > b:
            w += 1
        elif a == b:
            t += 1
        else:
            l += 1
    n = w + t + l
    return n, w, t, l


if __name__ == "__main__":
    A, K = 12, 11
    if "five" in sys.argv:
        counts, royal = five_card_counts()
        names = ["high", "pair", "two pair", "trips", "straight", "flush", "full", "quads", "sf(incl royal)"]
        print("5-card counts:", dict(zip(names, counts)), "royal:", royal, "total:", sum(counts))
    configs = {
        "no shared suit   (AsAh vs KdKc)": (((A, 0), (A, 1)), ((K, 2), (K, 3))),
        "one shared suit  (AsAh vs KsKd)": (((A, 0), (A, 1)), ((K, 0), (K, 2))),
        "two shared suits (AsAh vs KsKh)": (((A, 0), (A, 1)), ((K, 0), (K, 1))),
    }
    for name, (h1, h2) in configs.items():
        n, w, t, l = matchup(h1, h2)
        print(f"{name}: boards={n} AAwin={w} tie={t} KKwin={l} "
              f"win%={100*w/n:.4f} tie%={100*t/n:.4f} lose%={100*l/n:.4f} equityAA%={100*(w+t/2)/n:.4f}")
        sys.stdout.flush()
