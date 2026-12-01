"""Run against a library built with both the python and c-api features."""
import ctypes
import importlib.util
import json
import pathlib
import sys
import time


library = pathlib.Path(sys.argv[1]).resolve()
spec = importlib.util.spec_from_file_location("special_gomoku_engine", library)
sdk = importlib.util.module_from_spec(spec)
spec.loader.exec_module(sdk)

deck = {"plain": 11, "gravity": 2, "grow": 1, "mystery": 2}
config = json.dumps({"decks": [deck, deck]})
root = sdk.Simulation(config, 42)
original = root.observation()
branch = root.duplicate()
move = branch.legal_move_words()[:5]
assert branch.step(move) == 0
assert root.observation() == original
assert json.loads(branch.observation())["moveCount"] == 1
batch = sdk.Simulations()
batch.push(branch)
batch.push(root)
assert batch.step(move * 2) == [-1, 0]
assert len(batch.observations()) == 2 * sdk.BOARD_WORDS
seeds = list(range(256))
start = time.perf_counter()
expected = root.rollouts(seeds, 12)
print(f"Python: {len(seeds)} rollouts in {1000 * (time.perf_counter() - start):.2f} ms")

c = ctypes.CDLL(str(library))
ptr = ctypes.c_void_p
values = ctypes.POINTER(ctypes.c_int16)
c.sg_new.argtypes = (ctypes.c_char_p, ctypes.c_uint32)
c.sg_new.restype = ptr
c.sg_free.argtypes = (ptr,)
c.sg_clone.argtypes = (ptr,)
c.sg_clone.restype = ptr
c.sg_board.argtypes = (ptr, values, ctypes.c_size_t)
c.sg_board.restype = ctypes.c_size_t
c.sg_step.argtypes = (ptr, values)
c.sg_step.restype = ctypes.c_int16
c.sg_rollouts.argtypes = (ptr, ctypes.POINTER(ctypes.c_uint32), ctypes.c_size_t, ctypes.c_uint16, values)
c.sg_rollouts.restype = ctypes.c_size_t
game = c.sg_new(config.encode(), 42)
assert game
child = c.sg_clone(game)
assert child
try:
    buf = (ctypes.c_int16 * sdk.BOARD_WORDS)()
    assert c.sg_board(game, buf, len(buf)) == len(buf)
    assert list(buf) == root.board_words()
    assert c.sg_step(child, (ctypes.c_int16 * 5)(*move)) == 0
    assert c.sg_board(child, buf, len(buf)) == len(buf)
    assert list(buf) == branch.board_words()
    output = (ctypes.c_int16 * len(seeds))()
    seed_buffer = (ctypes.c_uint32 * len(seeds))(*seeds)
    start = time.perf_counter()
    assert c.sg_rollouts(game, seed_buffer, len(seeds), 12, output) == len(seeds)
    print(f"C ABI: {len(seeds)} rollouts in {1000 * (time.perf_counter() - start):.2f} ms")
    assert list(output) == expected
finally:
    c.sg_free(child)
    c.sg_free(game)
