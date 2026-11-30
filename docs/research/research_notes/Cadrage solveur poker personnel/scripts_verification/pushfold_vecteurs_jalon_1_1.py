import sys, re, itertools, time
import numpy as np
R='AKQJT98765432'
# grid index: row i, col j ; i==j pair ; i<j suited (high=R[i], low=R[j]) ; i>j offsuit (high=R[j], low=R[i])
def label(i,j):
    if i==j: return R[i]*2
    if i<j: return R[i]+R[j]+'s'
    return R[j]+R[i]+'o'
L=[label(i,j) for i in range(13) for j in range(13)]
idx={l:k for k,l in enumerate(L)}
def combos(l):
    r1,r2=R.index(l[0]),R.index(l[1])
    if len(l)==2: return [(r1*4+a,r2*4+b) for a,b in itertools.combinations(range(4),2)]
    if l[2]=='s': return [(r1*4+s,r2*4+s) for s in range(4)]
    return [(r1*4+a,r2*4+b) for a in range(4) for b in range(4) if a!=b]
CB=[combos(l) for l in L]
W=np.zeros((169,169))
for i in range(169):
    for j in range(169):
        W[i,j]=sum(1 for a in CB[i] for b in CB[j] if len({*a,*b})==4)
E=np.full((169,169),np.nan)
for m in re.finditer(r'(\S+) vs\. (\S+):\s+Alice: (\d+)/(\d+).*?\n\s+Bob:\s+(\d+)/(\d+).*?\n\s+Tie:\s+(\d+)/(\d+)',open(sys.argv[1]).read()):
    a,b=m.group(1),m.group(2); w,tot,l,_,ti,_=map(int,m.groups()[2:])
    e=(w+ti/2)/tot; E[idx[a],idx[b]]=e; E[idx[b],idx[a]]=1-e
assert not np.isnan(E).any()
print('Wsum',W.sum(),'W[AA,AA]',W[idx['AA'],idx['AA']],'W[AKs,AKs]',W[idx['AKs'],idx['AKs']],'W[AKo,AKo]',W[idx['AKo'],idx['AKo']],'W[AA,KK]',W[idx['AA'],idx['KK']],'W[AA,AKs]',W[idx['AA'],idx['AKs']],'W[AKo,72o]',W[idx['AKo'],idx['72o']])
print('idx AA',idx['AA'],'AKs',idx['AKs'],'AKo',idx['AKo'],'K9s',idx['K9s'],'72o',idx['72o'],'22',idx['22'])
for a,b in [('AA','KK'),('AKs','22'),('K9s','AA'),('72o','AKs'),('AA','AA')]:
    print('E',a,b,repr(float(E[idx[a],idx[b]])))
P=W/W.sum()
def solve(S,sbp=0.5,tol=1e-7,maxit=200000):
    A=S*(2*E-1)
    forced = S<=1.0
    Rj=np.zeros(169);Rf=np.zeros(169);Rc=np.zeros(169);Rb=np.zeros(169)
    ps=np.full(169,.5);pb=np.ones(169) if forced else np.full(169,.5)
    aps=np.zeros(169);apb=np.zeros(169);tw=0
    fold_sb=-min(sbp,S); win_blind=min(1.0,S); bbfold=-min(1.0,S)
    it=0
    def ev(ps,pb):
        val=(P*(ps[:,None]*(pb[None,:]*A+(1-pb[None,:])*win_blind)+(1-ps[:,None])*fold_sb)).sum()
        vj=(P*(pb[None,:]*A+(1-pb[None,:])*win_blind)).sum(1); vf=fold_sb*P.sum(1)
        brs=np.maximum(vj,vf).sum()
        vc=(P*(ps[:,None]*(-A))).sum(0); vfb=(P*(ps[:,None]*bbfold)).sum(0)
        brb=(vc.sum() if forced else np.maximum(vc,vfb).sum())+(P*((1-ps[:,None])*(-fold_sb))).sum()
        return val,(brs-val)+(brb+val)
    while it<maxit:
        it+=1
        vj=(P*(pb[None,:]*A+(1-pb[None,:])*win_blind)).sum(1); vf=fold_sb*P.sum(1)
        vc=(P*(ps[:,None]*(-A))).sum(0); vfb=(P*(ps[:,None]*bbfold)).sum(0)
        es=ps*vj+(1-ps)*vf; Rj=np.maximum(Rj+vj-es,0);Rf=np.maximum(Rf+vf-es,0)
        eb=pb*vc+(1-pb)*vfb; Rc=np.maximum(Rc+vc-eb,0);Rb=np.maximum(Rb+vfb-eb,0)
        d=Rj+Rf; ps=np.where(d>0,Rj/np.where(d>0,d,1),.5)
        if not forced:
            d=Rc+Rb; pb=np.where(d>0,Rc/np.where(d>0,d,1),.5)
        aps+=it*ps;apb+=it*pb;tw+=it
        if it%200==0:
            val,nc=ev(aps/tw,apb/tw)
            if nc/2<=tol: break
    ps=aps/tw;pb=apb/tw
    val,nc=ev(ps,pb)
    # conditional EVs
    pi=P.sum(1); pj=P.sum(0)
    evj=(P*(pb[None,:]*A+(1-pb[None,:])*win_blind)).sum(1)/pi
    reach=(P*ps[:,None]).sum(0)
    evc=(P*(ps[:,None]*(-A))).sum(0)/np.where(reach>0,reach,1)
    return dict(ps=ps,pb=pb,val=val,expl=nc/2,it=it,evj=evj,evc=evc)
cw=np.array([len(c) for c in CB])/1326.0
for S in [0.8,2,5,7,7.8,9,10,12,15,19,20,25]:
    t=time.time();r=solve(S)
    print(f"S={S} it={r['it']} t={time.time()-t:.1f}s val={r['val']:+.5f} expl={r['expl']:.2e} push%={100*(r['ps']*cw).sum():.2f} call%={100*(r['pb']*cw).sum():.2f}")
    hs=['K9s','K2s','A2o','22','JTs','72o','Q2o','63s','32o','AA','T7o','Q5o']
    print('  jam ',{h:round(float(r['ps'][idx[h]]),3) for h in hs})
    print('  call',{h:round(float(r['pb'][idx[h]]),3) for h in hs})
    print('  evj ',{h:round(float(r['evj'][idx[h]]),4) for h in hs})
    print('  evc ',{h:round(float(r['evc'][idx[h]]),4) for h in hs})
