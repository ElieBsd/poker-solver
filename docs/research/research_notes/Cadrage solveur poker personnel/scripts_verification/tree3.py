# Enumerate postflop betting trees (action nodes only), N players, 1 bet size, 1 raise size or all-in-only.
import sys
from functools import lru_cache
sys.setrecursionlimit(100000)

def count(nplayers, spr, bet_frac, raise_frac, force_allin=0.2, start_street=0, max_raises=99, donk=True):
    # returns dict: dec[street][n_live] decision nodes, actions total, terminals
    stats = {'dec':{}, 'act':{}, 'term_fold':0, 'term_sd':{}, 'term_allin_runout':{}}
    def add(d,k,v=1): d[k]=d.get(k,0)+v
    def street_start(street, pot, stacks, live):
        # live: tuple of bools (not folded); all-in if stack==0
        can_act=[i for i in range(nplayers) if live[i] and stacks[i]>1e-9]
        nl=sum(live)
        if street==3 or len(can_act)<=1:
            if street==3: add(stats['term_sd'],nl)
            else: add(stats['term_allin_runout'],(street,nl))
            return
        node(street,pot,stacks,live,tuple(0.0 for _ in range(nplayers)),tuple(False for _ in range(nplayers)),can_act[0],0)
    def nxt(i,live,stacks):
        j=(i+1)%nplayers
        while not(live[j] and stacks[j]>1e-9):
            j=(j+1)%nplayers
            if j==i: break
        return j
    def node(street,pot,stacks,live,comm,acted,p,nraise):
        # p to act
        maxc=max(comm); tocall=maxc-comm[p]
        nl=sum(live)
        acts=[]
        # fold
        if tocall>1e-9: acts.append('f')
        acts.append('c')
        # bet/raise
        if stacks[p]>tocall+1e-9 and nraise<max_raises:
            # is there anyone else who can respond? raising allowed if another live player has chips or hasn't matched
            others=[i for i in range(nplayers) if i!=p and live[i] and stacks[i]>1e-9]
            if others:
                acts.append('r')
        add(stats['dec'],(street,nl)); add(stats['act'],(street,nl),len(acts))
        for a in acts:
            st=list(stacks); cm=list(comm); lv=list(live); ac=list(acted); po=pot; nr=nraise
            if a=='f':
                lv[p]=False
                if sum(lv)==1:
                    stats['term_fold']+=1; continue
            elif a=='c':
                c=min(tocall,st[p]); st[p]-=c; cm[p]+=c; po+=c
            else:
                c=min(tocall,st[p]); potafter=po+c
                frac=bet_frac if maxc<1e-9 else raise_frac
                if frac is None: amt=st[p]-c  # all-in only
                else:
                    amt=frac*potafter
                    amt=min(amt,st[p]-c)
                    rem=st[p]-c-amt
                    if rem<=force_allin*(potafter+2*amt): amt=st[p]-c
                tot=c+amt; st[p]-=tot; cm[p]+=tot; po+=tot; nr+=1
                ac=[False]*nplayers
            ac[p]=True
            # street over? all live players with chips have acted and matched (or all-in)
            m=max(cm)
            pending=[i for i in range(nplayers) if lv[i] and st[i]>1e-9 and (not ac[i] or cm[i]<m-1e-9)]
            if not pending:
                # refund not modelled (equal stacks)
                street_start(street+1,po,tuple(st),tuple(lv))
            else:
                q=p
                while True:
                    q=(q+1)%nplayers
                    if q in pending: break
                node(street,po,tuple(st),tuple(lv),tuple(cm),tuple(ac),q,nr)
    street_start(start_street,1.0,tuple(float(spr) for _ in range(nplayers)),tuple(True for _ in range(nplayers)))
    return stats

def summarize(nplayers,spr,bet,rs,label,hands=(1176,1128,1081)):
    s=count(nplayers,spr,bet,rs)
    run=(1,49,49*48)
    dec=[0,0,0]; dec3=[0,0,0]; act=[0,0,0]
    for (st,nl),v in s['dec'].items():
        dec[st]+=v
        if nl==nplayers: dec3[st]+=v
    for (st,nl),v in s['act'].items(): act[st]+=v
    expanded=sum(dec[i]*run[i] for i in range(3))
    # memory: per (hand,action): regret+strategy
    def mem(bytes_per, H):
        return sum(act[i]*run[i]*H[i]*bytes_per for i in range(3))
    seq=sum(dec)
    nterm=s['term_fold']+sum(s['term_sd'].values())+sum(s['term_allin_runout'].values())
    print(f"{label:38s} N={nplayers} SPR={spr:>4}: action-seq dec nodes F/T/R={dec[0]}/{dec[1]}/{dec[2]} (full-way {dec3[0]}/{dec3[1]}/{dec3[2]}), actions F/T/R={act[0]}/{act[1]}/{act[2]}, board-expanded dec nodes={expanded:,}; "
          f"mem 100% ranges 16-bit={mem(4,hands)/2**30:.2f} GiB, 32-bit={mem(8,hands)/2**30:.2f} GiB; ranges~400 combos 16-bit={mem(4,(400,385,370))/2**30:.2f} GiB, 32-bit={mem(8,(400,385,370))/2**30:.2f} GiB; "
          f"bucketed(flop lossless 1176, turn 200, river 200 per action seq, 32-bit)={(act[0]*1176+act[1]*200+act[2]*200)*8/2**20:.2f} MiB; river-only-vs-turn share: river={act[2]*run[2]*hands[2]/(sum(act[i]*run[i]*hands[i] for i in range(3))):.1%}")
    return s,dec,act

for spr in (1,2,3,5,10,13,20):
    for n in (2,3):
        summarize(n,spr,0.66,None,"bet66 / raise=all-in only")
print()
for spr in (1,2,3,5,10,13,20):
    for n in (2,3):
        summarize(n,spr,0.66,1.0,"bet66 / raise pot (1 size)")
print()
for spr in (3,13):
    for n in (2,3):
        summarize(n,spr,0.75,1.0,"bet75 / raise 100% (GTOW ex.1 style)")
