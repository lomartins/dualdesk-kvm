"""Deterministic faults in a new preview ledger only. No device adapters."""

from .core import Blocked, Simulator


class LostAck(Simulator):
    def write(self, key, value):
        super().write(key, value)
        if key == "right.input" and value == self.inputs["right"]["mac"]:
            raise OSError(
                "simulated acknowledgement loss after second-panel input change"
            )


class Replug(Simulator):
    def write(self, key, value):
        super().write(key, value)
        self.epoch += 1


FAULTS = {"lost-ack": LostAck, "hotplug": Replug}


def rehearse(ledger, fault):
    if ledger.data["status"] != "empty" or fault not in FAULTS:
        raise Blocked("drill requires a new empty synthetic ledger")
    return ledger.simulate("all-mac", model=FAULTS[fault])
