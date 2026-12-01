import ctypes as c
import importlib.util
import json
import sys
import time
from pathlib import Path

if len(sys.argv) > 3 and sys.argv[3] != "--bench":
    spec = importlib.util.spec_from_file_location('special_gomoku_engine', sys.argv[3])
    sdk = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(sdk)
else:
    import special_gomoku_engine as sdk
cd = c.CDLL(sys.argv[2])
s16, u32, n, h, p = c.c_int16,c.c_uint32,c.c_size_t,c.c_void_p,c.c_char_p
def sig(name, out, *args):
    f = getattr(cd,name)
    f.argtypes,f.restype=args,out
    return f
new=sig('sg_new',h,p,u32)
duplicate=sig('sg_clone',h,h)
free=sig('sg_free',None,h)
board=sig('sg_board',n,h,c.POINTER(s16),n)
legal=sig('sg_legal_moves',n,h,c.POINTER(s16),n)
public=sig('sg_observation_legal_moves',n,p,c.POINTER(s16),n)
apply=sig('sg_step',s16,h,c.POINTER(s16))
roll=sig('sg_rollouts',n,h,c.POINTER(u32),n,c.c_uint16,c.POINTER(s16))
bnew=sig('sg_batch_new',h)
bfree=sig('sg_batch_free',None,h)
push=sig('sg_batch_push',c.c_bool,h,h)
bboard=sig('sg_batch_boards',n,h,c.POINTER(s16),n)
bapply=sig('sg_batch_step',c.c_bool,h,c.POINTER(s16),n,c.POINTER(s16))
def words(f,handle):
    size=f(handle,None,0)
    buf=(s16*size)()
    assert f(handle,buf,size)==size
    return list(buf)
def packed(seq):
    return (s16*len(seq))(*seq)
rows=Path(sys.argv[1]).read_text().splitlines()
for index,line in enumerate(rows):
    r=json.loads(line)
    position=json.dumps(r['position'])
    setup=json.dumps({'position':r['position'],'bags':r['bags']})
    root=sdk.Simulation(setup,r['seed'])
    branch=root.duplicate()
    batch=sdk.Simulations()
    assert sdk.legal_moves(position)==r['legal'], index
    assert root.legal_move_words()==r['legal'], index
    assert root.board_words()==r['pre'], index
    assert json.loads(root.observation())==r['position'], index
    assert branch.step(r['action'])==r['outcome'], index
    assert branch.board_words()==r['post'], index
    assert json.loads(branch.observation())==r['postObservation'], index
    assert root.board_words()==r['pre'], index
    assert json.loads(root.observation())==r['position'], index
    assert root.rollouts(r['seeds'],12)==r['rollouts'], index
    batch.push(root);batch.push(root)
    assert batch.step(r['packed'])==r['batchCodes'], index
    assert batch.observations()==r['batchBoards'], index
    root=new(setup.encode(),r['seed'])
    branch=duplicate(root)
    batch=bnew()
    assert words(public,position.encode())==r['legal'], index
    assert words(legal,root)==r['legal'], index
    assert words(board,root)==r['pre'], index
    assert apply(branch,packed(r['action']))==r['outcome'], index
    assert words(board,branch)==r['post'], index
    assert words(board,root)==r['pre'], index
    out=(s16*len(r['seeds']))()
    assert roll(root,(u32*len(r['seeds']))(*r['seeds']),len(out),12,out)==len(out)
    assert list(out)==r['rollouts'], index
    assert push(batch,root) and push(batch,root)
    codes=(s16*2)()
    assert bapply(batch,packed(r['packed']),len(codes),codes)
    assert list(codes)==r['batchCodes'], index
    assert words(bboard,batch)==r['batchBoards'], index
    bfree(batch);free(branch);free(root)
print('Python/PyO3 and C ABI:',len(rows),'fixtures equal to Rust')


if "--bench" in sys.argv:
    deck={'plain':18,'gravity':2,'mine':1}
    config=json.dumps({'decks':[deck,deck]})
    pyroot=sdk.Simulation(config,42)
    croot=new(config.encode(),42)
    for _ in range(8):
        a=pyroot.legal_move_words()
        k=len(a)//5//2*5
        pyroot.step(a[k:k+5]);assert apply(croot,packed(a[k:k+5]))==0
    a=pyroot.legal_move_words()
    pymoves=[a[k:k+5] for k in range(0,len(a),5)]
    cmoves=[packed(move) for move in pymoves]
    assert words(board,croot)==pyroot.board_words()
    def pytrial(count):
        start=time.perf_counter()
        for i in range(count):
            for m in pymoves:
                branch=pyroot.duplicate()
                branch.step(m)
            del branch
        return (time.perf_counter()-start)*1000
    def ctrial(count):
        start=time.perf_counter()
        for i in range(count):
            for m in cmoves:
                branch=duplicate(croot)
                apply(branch,m)
                free(branch)
        return (time.perf_counter()-start)*1000
    pytrial(35);ctrial(35)
    print(json.dumps({'python_search':[pytrial(200) for _ in range(5)],'ctypes_search':[ctrial(200) for _ in range(5)],'nodes':len(pymoves)*200}))
    free(croot)
