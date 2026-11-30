import sys, re, time, itertools
import numpy as np
t0=time.time()
RANKS='23456789TJQKA'
def classes():
    out=[]
    for i,a in enumerate(RANKS):
        for j,b in enumerate(RANKS):
            if i==j: out.append(a+b)
            elif i>j: out.append(a+b+'s'); out.append(a+b+'o')
    return out
CL=classes(); idx={c:i for i,c in enumerate(CL)}
assert len(CL)==169
def combos(c):
    r1,r2=RANKS.index(c[0]),RANKS.index(c[1])
    res=[]
    if len(c)==2:
        for s1,s2 in itertools.combinations(range(4),2): res.append((r1*4+s1,r2*4+s2))
    elif c[2]=='s':
        for s in range(4): res.append((r1*4+s,r2*4+s))
    else:
        for s1 in range(4):
            for s2 in range(4):
                if s1!=s2: res.append((r1*4+s1,r2*4+s2))
    return res
CB=[combos(c) for c in CL]
W=np.zeros((169,169))
for i in range(169):
    for j in range(169):
        n=0
        for a in CB[i]:
            sa=set(a)
            for b in CB[j]:
                if b[0] not in sa and b[1] not in sa: n+=1
        W[i,j]=n
assert abs(W.sum()-1326*1225)<1e-6
E=np.full((169,169),np.nan)
txt=open(sys.argv[1]).read()
for m in re.finditer(r'(\S+) vs\. (\S+):\s+Alice: (\d+)/(\d+).*?\n\s+Bob:\s+(\d+)/(\d+).*?\n\s+Tie:\s+(\d+)/(\d+)',txt):
    a,b=m.group(1),m.group(2)
    if a not in idx or b not in idx: 
        print('unknown',a,b); continue
    w,tot,l,_,ti,_=map(int,m.groups()[2:])
    e=(w+ti/2)/tot
    E[idx[a],idx[b]]=e; E[idx[b],idx[a]]=1-e
assert not np.isnan(E).any(), np.isnan(E).sum()
print('setup s',round(time.time()-t0,2), 'AA vs KK',E[idx['AA'],idx['KK']], 'AKs vs 22',E[idx['AKs'],idx['22']])
P=W/W.sum()  # joint prob of (sb class, bb class)
def solve(S,iters=20000):
    # payoff to SB (bb units), relative to start of hand before blinds
    A=S*(2*E-1)          # SB jam, BB call
    # CFR+ like regret matching+ with linear averaging
    rs=np.zeros(169); rb=np.zeros(169)
    ps=np.full(169,0.5); pb=np.full(169,0.5)
    aps=np.zeros(169); apb=np.zeros(169)
    for t in range(1,iters+1):
        # SB update: value of jam for each SB hand given pb
        vj=(P*(pb[None,:]*A+(1-pb[None,:])*1.0)).sum(1)   # weighted by joint prob
        vf=-0.5*P.sum(1)
        rs=np.maximum(rs+ (vj-vf)*1.0,0) if True else rs
        # regret matching+ on 2 actions: track regret for jam vs fold separately
        ps_new=None
        # BB update: value of call for each BB hand given ps
        vc=(P*(ps[:,None]*(-A))).sum(0)
        vfb=(P*(ps[:,None]*(-1.0))).sum(0)
        yield_none=None
        # two-action RM+: keep R_jam, R_fold
        if t==1:
            Rj=np.zeros(169); Rf=np.zeros(169); Rc=np.zeros(169); Rfb=np.zeros(169)
        ev_s=ps*vj+(1-ps)*vf
        Rj=np.maximum(Rj+vj-ev_s,0); Rf=np.maximum(Rf+vf-ev_s,0)
        ev_b=pb*vc+(1-pb)*vfb
        Rc=np.maximum(Rc+vc-ev_b,0); Rfb=np.maximum(Rfb+vfb-ev_b,0)
        den=Rj+Rf; ps=np.where(den>0,Rj/np.where(den>0,den,1),0.5)
        den=Rc+Rfb; pb=np.where(den>0,Rc/np.where(den>0,den,1),0.5)
        aps+=t*ps; apb+=t*pb
    aps/=iters*(iters+1)/2; apb/=iters*(iters+1)/2
    return aps,apb,A
def evaluate(S,ps,pb,A):
    val=(P*(ps[:,None]*(pb[None,:]*A+(1-pb[None,:])*1.0)+(1-ps[:,None])*(-0.5))).sum()
    # best responses
    vj=(P*(pb[None,:]*A+(1-pb[None,:])*1.0)).sum(1); vf=-0.5*P.sum(1)
    br_s=np.maximum(vj,vf).sum()
    vc=(P*(ps[:,None]*(-A))).sum(0); vfb=(P*(ps[:,None]*(-1.0))).sum(0)
    br_b=np.maximum(vc,vfb).sum() + (P*((1-ps[:,None])*0.5)).sum()
    # BB value = -val ; exploitability = (br_s - val) + (br_b - (-val))
    return val, (br_s-val)+(br_b+val)

cw=np.array([len(c) for c in CB])/1326.0
Pc=W/W.sum(1,keepdims=True)   # P(bb class | sb class)
def sc(h):
    i=idx[h]
    def ev(S):
        e_bb=1-E[i]            # bb equity vs this exact hand class
        call=(S*(2*e_bb-1) > -1.0)
        return (Pc[i]*np.where(call, S*(2*E[i]-1), 1.0)).sum()
    lo,hi=0.5,5000.0
    if ev(hi)>=-0.5: return float('inf')
    # find largest S with ev>=-0.5 (assume single crossing; scan)
    best=0; s=0.5
    while s<5000:
        if ev(s)>=-0.5: best=s
        s*=1.002
    return best
print('S-C (bb):',{h:round(sc(h),1) for h in ['AA','KK','AKs','AKo','QQ','AQs','A8o','K9o','J7s','86s','98s','K6o','22','K2s','A2o','JTs','72o','32o']})
for S in [20.0]:
    ps,pb,A=solve(S,3000)
    print('Nash push @20bb',{h:round(float(ps[idx[h]]),2) for h in ['A8o','K9o','J7s','86s','98s','K6o','AQs']})
for it in [100,300,1000]:
    t=time.time(); ps,pb,A=solve(10.0,it); v,ex=evaluate(10.0,ps,pb,A); print('iters',it,'expl bb',round(ex,5),'time s',round(time.time()-t,3))
for S in [7.5,7.8,8.0]:
    ps,pb,A=solve(S,3000); print(S, round(evaluate(S,ps,pb,A)[0],4))
