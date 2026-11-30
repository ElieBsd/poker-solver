import sys,io
_o=sys.stdout; sys.stdout=io.StringIO()
from scen import *
sys.stdout=_o
GBf=1024**3
def lines_for(depths):
    out=[]
    for line in ('L1','L2','L3','L4'):
        for S in depths:
            if line=='L3' and S<12: continue
            if line=='L4' and S<25: continue
            out.append((line,S))
    return out
def tier(name,depths,nflops,rule):
    sc=lines_for(depths); tt=0; fe=0; te=0; big=0; rows=[]
    for line,S in sc:
        pot,stack=scen(line,S); spr=stack/pot; tr=rule(spr)
        a,mx,f,t,st=avg_sizes(pot,stack,tr,HANDS[line])
        tref=a[0]/GBf*40
        tt+=tref; fe+=f; te+=t
        if mx/GBf>5: big+=1
        rows.append((line,S,round(spr,1),tr,round(a[0]/GBf,2),round(mx/GBf,2),round(tref)))
    n=len(sc)*nflops
    print(f"\n== {name}: {len(sc)} scenarios x {nflops} flops = {n} solves ==")
    print(f" sum t_ref per flop-set pass = {tt:.0f} s -> total ref time = {tt*nflops/3600:.0f} h (3700X@6T, 0.3%); avg {tt/len(sc):.0f} s/solve")
    print(f" M2 (/1.4) = {tt*nflops/3600/1.4:.0f} h ; Oracle A1 (x1.5) = {tt*nflops/3600*1.5:.0f} h")
    print(f" scenarios whose rainbow-flop RAM > 5 GiB (16-bit): {big}/{len(sc)}")
    print(f" flop layer: avg {fe/len(sc)/1e3:.1f}k elems/flop -> 3 B/elem raw = {3*fe*nflops/1e9:.2f} GB total raw")
    print(f" turn layer: avg {te/len(sc)/1e6:.2f}M elems/flop -> 1 B/elem raw = {te*nflops/1e9:.1f} GB total raw ; with per-action EV (3 B/elem) = {3*te*nflops/1e9:.1f} GB")
    return rows
rule=lambda spr: 'T3' if spr<=2.5 else ('T2' if spr<=6 else 'T1')
ruleB=lambda spr: 'T3' if spr<=2.5 else ('T2' if spr<=6 else 'T15')
tier('MINIMAL (T1 deep)',[8,12,20,30,50,100],95,rule)
r=tier('STANDARD (T1 deep)',[6,8,10,12,15,20,25,30,40,50,75,100,150],184,rule)
tier('STANDARD (T1.5 deep)',[6,8,10,12,15,20,25,30,40,50,75,100,150],184,ruleB)
tier('FULL (T1 deep)',[6,8,10,12,15,20,25,30,40,50,75,100,150],1755,rule)
# short-stack-only turn layer (S<=25)
tier('SHORT<=25bb only, 184 flops',[6,8,10,12,15,20,25],184,rule)
tier('SHORT<=25bb only, 1755 flops',[6,8,10,12,15,20,25],1755,rule)
