from treecount import *
# Validation against postflop-solver examples/file_io.rs comment: 11.50 MB (32-bit, full) and 0.79 MB (truncated to turn)
# Tree: turn start, bets "60%, e, a", raises "2.5x", pot 200, stack 900, add_allin 1.5, force 0.15, merge 0.1 (river donk 50% ignored here)
R='A K Q J T 9 8 7 6 5 4 3 2'.split(); ri={r:12-i for i,r in enumerate(R)}
def combos_oop():
    hands=set()
    def pair(r): 
        for a in range(4):
            for b in range(a+1,4): hands.add(((ri[r],a),(ri[r],b)))
    def suited(h,l):
        for s in range(4): hands.add(((ri[h],s),(ri[l],s)))
    def off(h,l):
        for a in range(4):
            for b in range(4):
                if a!=b: hands.add(((ri[h],a),(ri[l],b)))
    for r in 'AKQJT9876': pair(r)
    for l in 'KQJT98': suited('A',l)
    for l in '54': suited('A',l)
    for l in 'KQJ': off('A',l)
    for l in 'QJT9': suited('K',l)
    off('K','Q')
    for l in 'JT': suited('Q',l)
    suited('J','T')
    for l in '876': suited('9',l)
    for l in '765': suited('8',l)
    for l in '65': suited('7',l)
    suited('6','5'); suited('5','4')
    return hands
# suits: c=0,d=1,h=2,s=3 ; board Td 9d 6h Qc
board={(ri['T'],1),(ri['9'],1),(ri['6'],2)}  # private_cards are filtered by FLOP only (turn handled via valid indices)
oop=[h for h in combos_oop() if h[0] not in board and h[1] not in board]
print('OOP hands (flop-filtered):',len(oop),' IP hands: 250 (asserted in basic.rs)')
b=[[[0.6,'e','a'],[0.6,'e','a']]]*3; r=[[[X(2.5)],[X(2.5)]]]*3
st=count(Cfg(200,900,b,r,start=1))
S=storage(st,1,48,(len(oop),250),start=1)
MB=1024*1024
m32,full,turn,_=sizes(S,4)
print('turn act nodes',st[1]['act_nodes'],'river act nodes',st[2]['act_nodes'])
print('model mem32 = %.2f MB (example comment: 11.50 MB)'%(m32/MB))
# truncated (turn mode) incl. misc
turnsave=4*(2*S['per'][1]+S['perip'][1]+S['perch'][1])
print('model truncated storage = %.2f MB + misc (example comment: 0.79 MB incl. misc)'%(turnsave/MB))
print('misc nodes MB',64*S['nodes']/MB)
