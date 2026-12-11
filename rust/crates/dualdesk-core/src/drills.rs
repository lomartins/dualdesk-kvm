//! Falhas determinísticas num ledger de prévia novo. Sem adaptadores de dispositivo.

use crate::ledger::{Ledger, Model};
use crate::model::{input_code, Desk, DeskFault, Host, Mode, Simulator, World};
use crate::Blocked;
use serde_json::Value;

pub const FAULTS: [&str; 2] = ["lost-ack", "hotplug"];

/// Perde o ack depois de o segundo painel mudar para o Mac.
struct LostAck(Simulator);
/// Cada escrita é seguida de um replug (época nova).
struct Replug(Simulator);

impl Desk for LostAck {
    fn epoch(&self) -> u64 {
        self.0.epoch()
    }
    fn proofs(&self) -> Vec<String> {
        self.0.proofs()
    }
    fn read(&self) -> World {
        self.0.read()
    }
    fn write(&mut self, key: &str, value: Value) -> Result<(), DeskFault> {
        let lost = key == "right.input" && value == input_code("right", Host::Mac);
        self.0.write(key, value)?;
        if lost {
            return Err(DeskFault::Io(
                "simulated acknowledgement loss after second-panel input change".into(),
            ));
        }
        Ok(())
    }
}

impl Desk for Replug {
    fn epoch(&self) -> u64 {
        self.0.epoch()
    }
    fn proofs(&self) -> Vec<String> {
        self.0.proofs()
    }
    fn read(&self) -> World {
        self.0.read()
    }
    fn write(&mut self, key: &str, value: Value) -> Result<(), DeskFault> {
        self.0.write(key, value)?;
        self.0.epoch += 1;
        Ok(())
    }
}

pub fn rehearse(ledger: &mut Ledger, fault: &str) -> Result<Value, Blocked> {
    if ledger.data.status != "empty" || !FAULTS.contains(&fault) {
        return Err(Blocked::new("drill requires a new empty synthetic ledger"));
    }
    let lost: &Model = &|w| Box::new(LostAck(Simulator::with_world(w)));
    let replug: &Model = &|w| Box::new(Replug(Simulator::with_world(w)));
    let model = if fault == "lost-ack" { lost } else { replug };
    ledger.simulate_with(Mode::AllMac, None, model)
}
