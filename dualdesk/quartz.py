"""Read-only macOS CoreGraphics inventory. No layout mutator is imported."""

import ctypes as C
import hashlib
import re
import struct
import sys

from .core import Blocked


def online():
    if sys.platform != "darwin":
        raise Blocked("CoreGraphics requires macOS")
    lib = C.CDLL("/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics")
    u = C.c_uint32
    listing = lib.CGGetOnlineDisplayList
    listing.argtypes = [u, C.POINTER(u), C.POINTER(u)]
    listing.restype = C.c_int32
    count = u()
    ids = (u * 64)()
    if listing(len(ids), ids, C.byref(count)) or not 0 < count.value < len(ids):
        raise Blocked("online inventory unavailable or truncated")
    specs = [
        ("CGDisplayIsBuiltin", u),
        ("CGDisplayVendorNumber", u),
        ("CGDisplayModelNumber", u),
        ("CGDisplaySerialNumber", u),
        ("CGDisplayIsActive", u),
        ("CGDisplayIsAsleep", u),
        ("CGDisplayPixelsWide", C.c_size_t),
        ("CGDisplayPixelsHigh", C.c_size_t),
    ]
    funcs = []
    for name, ret in specs:
        f = getattr(lib, name, None)
        if f is None:
            raise Blocked("missing CoreGraphics query")
        f.argtypes = [u]
        f.restype = ret
        funcs.append(f)
    return sorted((i, *(f(i) for f in funcs)) for i in ids[: count.value])


def observe(digest, inventory=online):
    if not re.fullmatch(r"[a-f0-9]{64}", digest):
        raise Blocked("expected fingerprint of vendor/model/serial")
    rows = inventory()
    matches = [
        row
        for row in rows
        if all(row[2:5])
        and hashlib.sha256(struct.pack(">III", *row[2:5])).hexdigest() == digest
    ]
    if len(matches) != 1 or matches[0][1] or inventory() != rows:
        raise Blocked("panel missing, internal, ambiguous or inventory changed")
    row = matches[0]
    return dict(active=bool(row[5]), asleep=bool(row[6]), pixels=list(row[7:9]))
