import importlib.util,sys,io,contextlib
spec=importlib.util.spec_from_file_location('tree3','tree3.py')
m=importlib.util.module_from_spec(spec)
with contextlib.redirect_stdout(io.StringIO()): spec.loader.exec_module(m)
H=(1176,1128,1081)
for start,name in ((2,'RIVER-only subgame (1 board)'),(1,'TURN subgame (turn+46..48 rivers)')):
    for n in (2,3):
        for spr in (0.5,1,2,3,5,10):
            for label,b,r in (("bet66/raise all-in",0.66,None),("bet66/raise pot",0.66,1.0)):
                s=m.count(n,spr,b,r,start_street=start)
                dec={}; act={}
                for (st,nl),v in s['dec'].items(): dec[st]=dec.get(st,0)+v
                for (st,nl),v in s['act'].items(): act[st]=act.get(st,0)+v
                if start==2:
                    mem=act.get(2,0)*H[2]*8
                    exp=dec.get(2,0)
                else:
                    mem=act.get(1,0)*H[1]*8+act.get(2,0)*48*H[2]*8
                    exp=dec.get(1,0)+dec.get(2,0)*48
                print(f"{name:34s} N={n} SPR={spr:>4} {label:20s} dec nodes T/R={dec.get(1,0)}/{dec.get(2,0)} expanded={exp:,} mem32bit(100% ranges)={mem/2**20:.1f} MiB  (400 combos: {mem/2**20*370/1081:.1f} MiB)")
