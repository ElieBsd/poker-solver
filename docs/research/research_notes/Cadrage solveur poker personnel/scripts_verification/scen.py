from treecount import *
import treecount as tc
MB=1024*1024; GB=1024*MB
w={'rainbow':6864,'two-tone':10296,'monotone':1144,'paired-rb':1872,'paired-tt':1872,'trips':52}; tot=22100
ISO={k:iso_counts(FLOPS[k]) for k in FLOPS}
def tree2(name):
    if name=='T15':
        b=[[[0.33,0.75],[0.33,0.75]],[[0.75],[0.75]],[[0.5,1.25],[0.5,1.25]]]; r=[[[X(3.0)],[X(3.0)]]]*3
        return b,r
    return tree(name)
def avg_sizes(pot,stack,name,h):
    b,r=tree2(name); st=count(Cfg(pot,stack,b,r))
    out=[0,0,0,0]; mx=0
    for k in FLOPS:
        T,TR=ISO[k]; s=sizes(storage(st,T,TR,h))
        mx=max(mx,s[0])
        for i in range(4): out[i]+=w[k]*s[i]/tot
    # element counts for flop/turn (avg) for custom-format estimates
    Tavg=sum(w[k]*ISO[k][0] for k in w)/tot
    S=storage(st,Tavg,1,h)
    return out,mx,S['per'][0],S['per'][1],st
U=100
HANDS={'L1':(880,820),'L2':(620,750),'L3':(270,410),'L4':(210,330)}
def scen(line,S):
    if line=='L1': return 2*U,(S-1)*U
    if line=='L2': return (4*U,(S-2)*U) if S<=40 else (5*U,int((S-2.5)*U))
    if line=='L3': return 7*U,int((S-3.5)*U)
    if line=='L4': return (16*U,(S-8)*U) if S<=40 else (20*U,(S-10)*U)
def pick(spr):
    return 'T3' if spr<=2.5 else ('T2' if spr<=6 else 'T1')
print("line S(bb) SPR tree | mem16 avg GB (max rb) | t_ref(0.3%) s | flopsave16 KB | turnsave16 MB | flop elems k | turn elems M")
depths=[6,8,10,12,15,20,25,30,40,50,75,100,150]
tot_t=0;n=0
rows=[]
for line in ('L1','L2','L3','L4'):
    for S in depths:
        if line=='L3' and S<12: continue
        if line=='L4' and S<25: continue
        pot,stack=scen(line,S); spr=stack/pot
        for name in ([pick(spr)] + (['T15'] if spr>6 else []) + (['T2'] if 6<spr<=14 else [])):
            a,mx,fe,te,st=avg_sizes(pot,stack,name,HANDS[line])
            t=a[0]/GB*40
            print(f"{line} {S:>4} {spr:5.1f} {name:>4} | {a[0]/GB:6.2f} ({mx/GB:5.2f}) | {t:6.0f} | {a[3]/1024:6.0f} | {a[2]/MB:6.1f} | {fe/1e3:6.1f} | {te/1e6:6.2f}")
# sensitivity: raise options & all-in thresholds for a fixed spot (pot 4bb, stack 18bb SPR 4.5, 1000/1000)
print("\n-- sensitivity at SPR 4.5 and 12, 1000 hands each, mem16 avg GB --")
for spr in (4.5,12,24.5):
    for label,kw,name in [('T2 base',{},'T2'),('T2 add_allin=0 (no auto all-in)',{'add_allin':0.0},'T2'),('T2 force_allin=0.3',{'force_allin':0.3},'T2'),('T2 merge=0.2',{'merge':0.2},'T2'),('T1 base',{},'T1'),('T3 base',{},'T3')]:
        b,r=tree2(name); pot=4*U; stack=int(spr*pot)
        st=count(Cfg(pot,stack,b,r,**kw)); o=0
        for k in FLOPS:
            T,TR=ISO[k]; o+=w[k]*sizes(storage(st,T,TR))[0]/tot
        print(f"SPR {spr:>5} {label:35s} {o/GB:7.2f} GB  nodes F/T/R {st[0]['act_nodes']}/{st[1]['act_nodes']}/{st[2]['act_nodes']}")
    # raise-cap variant: T2 bets but raises = all-in only
    b,r=tree2('T2'); r=[[['a'],['a']]]*3
    st=count(Cfg(4*U,int(spr*4*U),b,r)); o=sum(w[k]*sizes(storage(st,*ISO[k]))[0] for k in FLOPS)/tot
    print(f"SPR {spr:>5} {'T2 bets, raise=all-in only':35s} {o/GB:7.2f} GB  nodes F/T/R {st[0]['act_nodes']}/{st[1]['act_nodes']}/{st[2]['act_nodes']}")
