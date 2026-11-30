#!/usr/bin/env python3
"""Re-implementation (counting only) of b-inary/postflop-solver action_tree.rs + memory model.
Estimates node counts and storage for HU postflop trees. Not the original code; used for sizing estimates."""
import sys, itertools
from functools import lru_cache

FOLD, CHECK, CALL, BET, RAISE, ALLIN, NONE, CHANCE = range(8)
ORDER = {FOLD:0, CHECK:1, CALL:2, BET:3, RAISE:4, ALLIN:5}

class Cfg:
    def __init__(s, pot, stack, bets, raises, add_allin=1.5, force_allin=0.15, merge=0.1, start=0):
        s.pot=pot; s.stack=stack; s.bets=bets; s.raises=raises
        s.add_allin=add_allin; s.force_allin=force_allin; s.merge=merge; s.start=start

def rnd(x):
    # Rust f64::round = half away from zero
    import math
    return int(math.floor(x+0.5)) if x>=0 else -int(math.floor(-x+0.5))

def merge_bet_actions(actions, pot, offset, param):
    EPS=1e-12
    cur=2**31-1; ret=[]
    for a in reversed(actions):
        amt = a[1] if a[0] in (BET,RAISE,ALLIN) else -1
        if amt>0:
            ratio=(amt-offset)/pot; cur_ratio=(cur-offset)/pot
            thr=(cur_ratio-param)/(1.0+param)
            if ratio < thr*(1.0-EPS):
                ret.append(a); cur=amt
        else:
            ret.append(a)
    ret.reverse(); return ret

def actions_for(cfg, street, player, amount, info):
    prev_action, num_bets, allin_flag, oop_call, stack, prev_amount = info
    opp=player^1
    ps, os_ = stack[player], stack[opp]
    to_call = ps-os_
    pot = cfg.pot + 2*(amount+to_call)
    max_amount = os_+prev_amount
    min_amount = max(1, min(prev_amount+to_call, max_amount))
    spr_after_call = os_/pot
    nrem = 3-street
    def geo(ns, maxr=float('inf')):
        ratio=((2*spr_after_call+1)**(1.0/ns)-1)/2
        return rnd(pot*min(ratio,maxr))
    acts=[]
    if prev_action in (NONE, CHECK, CHANCE):
        acts.append((CHECK,0))
        for b in cfg.bets[street][player]:
            if b=='a': acts.append((ALLIN,max_amount))
            elif b=='e': acts.append((BET,geo(nrem)))
            else: acts.append((BET, rnd(pot*b)))
        if max_amount <= rnd(pot*cfg.add_allin): acts.append((ALLIN,max_amount))
    else:
        acts.append((FOLD,0)); acts.append((CALL,0))
        if not allin_flag:
            for r in cfg.raises[street][player]:
                if r=='a': acts.append((ALLIN,max_amount))
                elif isinstance(r,tuple) and r[0]=='x': acts.append((RAISE, rnd(prev_amount*r[1])))
                elif r=='e': acts.append((RAISE, prev_amount+geo(max(nrem-num_bets+1,1))))
                else: acts.append((RAISE, prev_amount+rnd(pot*r)))
            if max_amount <= prev_amount + rnd(pot*cfg.add_allin): acts.append((ALLIN,max_amount))
    def above(a):
        d=a-prev_amount; new_pot=pot+2*d
        return max_amount <= a + rnd(new_pot*cfg.force_allin)
    out=[]
    for t,a in acts:
        if t in (BET,RAISE):
            c=max(min_amount,min(a,max_amount))
            if above(c): out.append((ALLIN,max_amount))
            else: out.append((t,c))
        else: out.append((t,a))
    out=sorted(set(out), key=lambda x:(ORDER[x[0]],x[1]))
    out=merge_bet_actions(out,pot,prev_amount,cfg.merge)
    return out, to_call

def count(cfg):
    """returns per-street dict: elems[player], nodes(all), roots (nodes after chance/root), chance nodes"""
    st=[{'el':[0,0],'nodes':0,'roots':0,'chance':0,'act_nodes':0,'max_act':0} for _ in range(3)]
    sys.setrecursionlimit(10000)
    def rec_action(street, player, amount, info, is_root):
        acts,to_call = actions_for(cfg, street, player, amount, info)
        s=st[street]; s['nodes']+=1; s['act_nodes']+=1
        s['el'][player]+=len(acts); s['max_act']=max(s['max_act'],len(acts))
        if is_root: s['roots']+=1
        prev_action,num_bets,allin_flag,oop_call,stack,prev_amount = info
        for t,a in acts:
            stack2=list(stack); nb=num_bets; af=allin_flag; oc=oop_call; pa=prev_amount; amt=amount
            if t==FOLD:
                s['nodes']+=1; continue
            if t==CHECK:
                oc=False
                ninfo=(CHECK,nb,af,oc,tuple(stack2),pa)
                if player==0: rec_action(street,1,amt,ninfo,False)
                else: after_call(street,amt,ninfo)
            elif t==CALL:
                amt+=to_call
                nb=0; oc=(player==0); stack2[player]=stack2[player^1]; pa=0
                after_call(street,amt,(CALL,nb,af,oc,tuple(stack2),pa))
            else:
                amt+=to_call
                tc=stack2[player]-stack2[player^1]
                nb+=1; af=(t==ALLIN); stack2[player]-= a-pa+tc; pa=a
                rec_action(street,player^1,amt,(t,nb,af,oc,tuple(stack2),pa),False)
    def after_call(street, amount, info):
        s=st[street]
        if street==2:
            s['nodes']+=1; return  # showdown terminal
        s['nodes']+=1; s['chance']+=1
        prev_action,nb,af,oc,stack,pa=info
        ninfo=(CHANCE,nb,af,oc,stack,pa)
        if not af:
            rec_action(street+1,0,amount,ninfo,True)
        else:
            if street==0:
                st[1]['nodes']+=1; st[1]['chance']+=1
                st[2]['nodes']+=1
            else:
                st[2]['nodes']+=1
    rec_action(cfg.start,0,0,(NONE,0,False,False,(cfg.stack,cfg.stack),0),True)
    return st

# ---- isomorphism multipliers (suit-symmetric ranges assumed) ----
def iso_counts(flop):
    """flop: list of (rank,suit). returns T (#turn cards kept), TR (sum over kept turns of #river kept)"""
    def ranksets(board):
        rs=[0,0,0,0]
        for r,s in board: rs[s]|=1<<r
        return rs
    def kept(board):
        rs=ranksets(board); skip=set()
        for s1 in range(1,4):
            for s2 in range(s1):
                if rs[s1]==rs[s2]: skip.add(s1); break
        return [(r,s) for r in range(13) for s in range(4) if (r,s) not in board and s not in skip]
    turns=kept(flop); TR=0
    for t in turns: TR+=len(kept(flop+[t]))
    return len(turns),TR

FLOPS={'rainbow':[(12,0),(7,1),(2,2)],'two-tone':[(12,0),(7,0),(2,1)],'monotone':[(12,0),(7,0),(2,0)],
       'paired-rb':[(12,0),(12,1),(5,2)],'paired-tt':[(12,0),(12,1),(5,0)],'trips':[(12,0),(12,1),(12,2)]}

def storage(st, T, TR, h=(1000,1000), start=0):
    mult=[1,T,TR] if start==0 else ([0,1,TR] if start==1 else [0,0,1])
    ns=sum(mult[i]*(st[i]['el'][0]*h[0]+st[i]['el'][1]*h[1]) for i in range(3))
    nip=sum(mult[i]*st[i]['roots']*h[1] for i in range(3))
    nch=sum(mult[i]*st[i]['chance']*h[0] for i in range(3))
    nodes=sum(mult[i]*st[i]['nodes'] for i in range(3))
    per=[mult[i]*(st[i]['el'][0]*h[0]+st[i]['el'][1]*h[1]) for i in range(3)]
    perip=[mult[i]*st[i]['roots']*h[1] for i in range(3)]
    perch=[mult[i]*st[i]['chance']*h[0] for i in range(3)]
    return dict(ns=ns,nip=nip,nch=nch,nodes=nodes,per=per,perip=perip,perch=perch)

def sizes(S, nb=2):
    mem = nb*(2*S['ns']+S['nip']+S['nch']) + 64*S['nodes']
    full_save = nb*S['ns']
    turn_save = nb*(2*(S['per'][0]+S['per'][1]) + S['perip'][0]+S['perip'][1] + S['perch'][0]+S['perch'][1])
    flop_save = nb*(2*S['per'][0] + S['perip'][0] + S['perch'][0])
    return mem, full_save, turn_save, flop_save

X=lambda v:('x',v)
def tree(name):
    if name=='T1':  # 1 size per street + all-in rule
        b=[[[0.33],[0.33]],[[0.66],[0.66]],[[0.75],[0.75]]]; r=[[[X(3.0)],[X(3.0)]]]*3
    elif name=='T2':
        b=[[[0.33,0.75],[0.33,0.75]],[[0.5,1.0],[0.5,1.0]],[[0.5,1.0],[0.5,1.0]]]; r=[[[X(3.0)],[X(3.0)]]]*3
    elif name=='T3':
        b=[[[0.33,0.66,1.0],[0.33,0.66,1.0]],[[0.33,0.75,1.25],[0.33,0.75,1.25]],[[0.33,0.75,1.5],[0.33,0.75,1.5]]]; r=[[[0.5,1.0],[0.5,1.0]]]*3
    return b,r

if __name__=='__main__':
    for k,f in FLOPS.items(): print(k, iso_counts(f))
    # class-weighted average multipliers over 22100 flops
    w={'rainbow':6864,'two-tone':10296,'monotone':1144,'paired-rb':1872,'paired-tt':1872,'trips':52}
    tot=sum(w.values()); print('total',tot)
    Tavg=sum(w[k]*iso_counts(FLOPS[k])[0] for k in w)/tot; TRavg=sum(w[k]*iso_counts(FLOPS[k])[1] for k in w)/tot
    print('avg T,TR',Tavg,TRavg)
    MB=1024*1024
    UNIT=100  # chips per bb
    print("\n=== FLOP solves, per 1000 hands/player, two-tone flop & weighted avg; sizes in MB (16-bit) ===")
    print("tree SPR | act nodes F/T/R | mem16 rb | mem16 tt | mem16 mono | mem16 avg | mem32 avg | fullsave16 avg | turnsave16 avg | flopsave16 avg")
    for name in ('T1','T2','T3'):
        b,r=tree(name)
        for spr in (0.5,1,2,3.5,5,7,10,13,20,30,50,75):
            pot=4*UNIT; stack=int(spr*pot)
            st=count(Cfg(pot,stack,b,r))
            res={}
            for k in FLOPS:
                T,TR=iso_counts(FLOPS[k]); res[k]=sizes(storage(st,T,TR))
            avg=[sum(w[k]*res[k][i] for k in w)/tot for i in range(4)]
            T,TR=Tavg,TRavg
            m32=sizes(storage(st,Tavg,TRavg),4)[0]
            print(f"{name} {spr:>4} | {st[0]['act_nodes']}/{st[1]['act_nodes']}/{st[2]['act_nodes']} | {res['rainbow'][0]/MB:8.1f} | {res['two-tone'][0]/MB:8.1f} | {res['monotone'][0]/MB:8.1f} | {avg[0]/MB:8.1f} | {m32/MB:8.1f} | {avg[1]/MB:8.1f} | {avg[2]/MB:7.2f} | {avg[3]/MB:6.3f}")
    print("\n=== TURN solves (turn+river), per 1000 hands/player, R=48 rivers (no iso) and ~avg; MB 16-bit / 32-bit ===")
    for name in ('T1','T2','T3'):
        b,r=tree(name)
        for spr in (0.5,1,2,3.5,5,7,10,13,20,30):
            pot=4*UNIT; stack=int(spr*pot)
            st=count(Cfg(pot,stack,b,r,start=1))
            S=storage(st,1,48,start=1); S2=storage(st,1,40,start=1)
            print(f"{name} turn SPR {spr:>4} | nodes T/R {st[1]['act_nodes']}/{st[2]['act_nodes']} | mem16 {sizes(S)[0]/MB:7.2f} MB | mem32 {sizes(S,4)[0]/MB:7.2f} MB | mem16(R=40) {sizes(S2)[0]/MB:7.2f}")
    print("\n=== RIVER solves, per 1000 hands/player; MB ===")
    for name in ('T1','T2','T3'):
        b,r=tree(name)
        for spr in (0.5,1,2,3.5,5,10,20):
            pot=4*UNIT; stack=int(spr*pot)
            st=count(Cfg(pot,stack,b,r,start=2))
            S=storage(st,1,1,start=2)
            print(f"{name} river SPR {spr:>4} | act nodes {st[2]['act_nodes']} total nodes {st[2]['nodes']} | mem16 {sizes(S)[0]/MB:6.3f} MB | mem32 {sizes(S,4)[0]/MB:6.3f} MB")
