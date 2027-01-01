"""Run the generated gameplay ABI without opening Unreal Editor."""
import ctypes as c
from pathlib import Path
import sys

plugin = Path(sys.argv[1] if len(sys.argv)>1 else "release/DyroBridge")
lib = c.CDLL(str((plugin / "ThirdParty/Win64/DyroLogic.dll").resolve()))


def function(name, result, *args):
    fn = getattr(lib, "dyro_export_" + name)
    fn.restype = c.c_bool
    fn.argtypes = [*args, c.POINTER(result)]

    def invoke(*values):
        out = result()
        if not fn(*values, c.byref(out)):
            raise RuntimeError("Dyro export failed: " + name)
        return out.value
    return invoke


damage = function("damage_after_armor", c.c_int64, c.c_int64, c.c_int64)
dash = function("can_dash", c.c_bool, c.c_double, c.c_bool)
blend = function("blend_speed", c.c_double, c.c_double, c.c_double, c.c_double)
assert damage(42, 12) == 30
assert damage(5, 10) == 0
assert damage(99, -1) == 99
assert damage(2**40, 1) == 2**40 - 1
assert dash(25, True)
assert not dash(24.9, True)
assert not dash(100, False)
assert blend(4, 8, -1) == 4
assert blend(4, 8, .25) == 5
assert blend(4, 8, 2) == 8
print("PASS: 10 calls through generated Win64 DLL exports")
