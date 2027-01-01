"""Loads the built plugin as a host would and reads what it offers."""

import ctypes
import pathlib
import platform
import sys

U32, PTR, TEXT = ctypes.c_uint32, ctypes.c_void_p, ctypes.c_char_p


class Entry(ctypes.Structure):
    _fields_ = [
        ("version", U32 * 3),
        ("init", ctypes.CFUNCTYPE(ctypes.c_bool, TEXT)),
        ("deinit", ctypes.CFUNCTYPE(None)),
        ("get_factory", ctypes.CFUNCTYPE(PTR, TEXT)),
    ]


class Descriptor(ctypes.Structure):
    _fields_ = [("version", U32 * 3), ("id", TEXT), ("name", TEXT)]


class Factory(ctypes.Structure):
    _fields_ = [
        ("count", ctypes.CFUNCTYPE(U32, PTR)),
        ("descriptor", ctypes.CFUNCTYPE(ctypes.POINTER(Descriptor), PTR, U32)),
    ]


root = pathlib.Path(sys.argv[1]).resolve()
clap, vst3 = {
    "Darwin": ("Polysat.clap/Contents/MacOS/Polysat", "Polysat.vst3/Contents/MacOS/Polysat"),
    "Windows": ("Polysat.clap", "Polysat.vst3/Contents/x86_64-win/Polysat.vst3"),
    "Linux": ("Polysat.clap", "Polysat.vst3/Contents/x86_64-linux/Polysat.so"),
}[platform.system()]

entry = Entry.in_dll(ctypes.CDLL(str(root / clap)), "clap_entry")
assert entry.init(str(root / "Polysat.clap").encode())
at = entry.get_factory(b"clap.plugin-factory")
factory = ctypes.cast(at, ctypes.POINTER(Factory)).contents
found = [factory.descriptor(at, i).contents for i in range(factory.count(at))]
found = [(p.id.decode(), p.name.decode()) for p in found]
assert found == [("com.zerosize-audio.polysat", "Polysat")], found
print("CLAP", found)
entry.deinit()

library = ctypes.CDLL(str(root / vst3))
library.GetPluginFactory.restype = PTR
assert library.GetPluginFactory()
print("VST3 has a factory")
