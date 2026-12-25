//! `ait start`, `stop` and `restart`.

use super::{Ait, Outcome};

impl Ait {
    pub(super) fn start(&self) -> Outcome {
        let client = self.client();
        if client.is_running() {
            println!("already running");
            return Ok(());
        }
        client.start()?;
        println!("started");
        Ok(())
    }

    pub(super) fn stop(&self) -> Outcome {
        self.client().stop();
        println!("stopped");
        Ok(())
    }

    pub(super) fn restart(&self) -> Outcome {
        let client = self.client();
        client.stop();
        client.start()?;
        println!("restarted");
        Ok(())
    }
}
