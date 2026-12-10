"""An isolated desk model. Synthetic input values must not be used with hardware."""

from copy import deepcopy

MODES = {
    "all-linux": ("linux", "linux"),
    "all-mac": ("mac", "mac"),
    "split": ("linux", "mac"),
}
SIDES = ("left", "right")
HOSTS = ("linux", "mac")
# Deliberately artificial codes, distinct per panel; not port recommendations.
INPUTS = {"left": {"linux": 101, "mac": 102}, "right": {"linux": 112, "mac": 111}}


class Blocked(ValueError):
    pass


PROOFS = frozenset(
    {"rollback", "layout", "identity", "hosts", "authorization", "driver"}
)


class Simulator:
    inputs = INPUTS
    proofs = PROOFS
    epoch = 1

    def write(self, key, value):
        if key == "internal" or key not in self.world:
            raise Blocked("not an external action")
        self.world[key] = value

    def __init__(self, world=None):
        self.world = (
            deepcopy(world)
            if world is not None
            else {
                **{f"{s}.{h}": h == "linux" for s in SIDES for h in HOSTS},
                **{f"{s}.input": INPUTS[s]["linux"] for s in SIDES},
                "keyboard": "linux",
                "mouse": "linux",
                "internal": "unchanged-fixture",
            }
        )

    def read(self):
        return deepcopy(self.world)


def desired(before, mode):
    if mode not in MODES:
        raise Blocked("unknown profile")
    after = dict(before)
    for side, host in zip(SIDES, MODES[mode]):
        after[f"{side}.input"] = INPUTS[side][host]
        for h in HOSTS:
            after[f"{side}.{h}"] = h == host
    if mode != "split":
        after["keyboard"] = after["mouse"] = MODES[mode][0]
    return after


def steps(before, mode):
    after = desired(before, mode)
    keys = []
    for s, h in zip(SIDES, MODES[mode]):
        other = next(o for o in HOSTS if o != h)
        keys.extend([f"{s}.{h}", f"{s}.input", f"{s}.{other}"])
    keys.extend(["keyboard", "mouse"])
    return [(k, after[k]) for k in keys if after[k] != before[k]]


def valid_world(w):
    return (
        isinstance(w, dict)
        and w.keys() == Simulator().world.keys()
        and w["internal"] == "unchanged-fixture"
        and all(w[h] in HOSTS for h in ("keyboard", "mouse"))
        and all(type(w[f"{s}.{h}"]) is bool for s in SIDES for h in HOSTS)
        and all(
            type(w[f"{s}.input"]) is int and w[f"{s}.input"] in INPUTS[s].values()
            for s in SIDES
        )
    )


def transition(d, mode):
    """Verify full before/after images; never compensate a different generation."""
    epoch = d.epoch

    def observe():
        if epoch != d.epoch or d.proofs != PROOFS:
            raise Blocked("capability or generation changed")
        w = d.read()
        if epoch != d.epoch or d.proofs != PROOFS or not valid_world(w):
            raise Blocked("unknown snapshot")
        return w

    initial = observe()
    if mode not in MODES or any(
        initial[f"{s}.{h}"] != (initial[f"{s}.input"] == INPUTS[s][h])
        for s in SIDES
        for h in HOSTS
    ):
        raise Blocked("unknown request or initial input/layout disagreement")
    expected = initial.copy()
    attempted, restored = [], []
    try:
        for k, value in steps(initial, mode):
            if observe() != expected:
                raise Blocked("state changed before write")
            attempted.append(k)
            expected[k] = value
            d.write(k, value)
            if observe() != expected:
                raise Blocked("readback mismatch")
        if observe() != desired(initial, mode):
            raise Blocked("final snapshot mismatch")
        status = "simulated-verified"
    except (Blocked, OSError):
        status = "recovery-required"
        try:
            for k in reversed(attempted):
                current = observe()
                # A lost acknowledgement may mean applied OR unchanged; nothing else.
                previous = dict(expected, **{k: initial[k]})
                if current != expected and current != previous:
                    raise Blocked("ambiguous outcome")
                if current != previous:
                    d.write(k, initial[k])
                    if observe() != previous:
                        raise Blocked("rollback not verified")
                    restored.append(k)
                expected = previous
            if observe() == initial:
                status = "rolled-back"
        except (Blocked, OSError):
            pass
    return {"status": status, "attempted": attempted, "restored": restored}
