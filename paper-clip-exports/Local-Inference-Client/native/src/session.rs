use std::sync::{Arc, Mutex};

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    StaleSession,
    Busy,
    Unavailable,
    InvalidRequest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ticket {
    pub generation: u64,
    pub request_id: String,
}

#[derive(Debug)]
pub struct Session {
    generation: u64,
    revision: u64,
    active: Option<Ticket>,
    sequence: u64,
    ready: bool,
}

pub type SharedSession = Arc<Mutex<Session>>;

impl Default for Session {
    fn default() -> Self {
        Self {
            generation: 1,
            revision: 0,
            active: None,
            sequence: 0,
            ready: false,
        }
    }
}

impl Session {
    pub fn touch(&mut self) {
        self.revision += 1;
    }
    pub fn generation(&self) -> u64 {
        self.generation
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn active(&self) -> Option<&Ticket> {
        self.active.as_ref()
    }
    pub fn check(&self, expected: u64) -> Result<(), Error> {
        if expected != self.generation {
            Err(Error::StaleSession)
        } else {
            Ok(())
        }
    }
    // Caller holds the shared mutex for both generation check and commit.
    pub fn set_ready(&mut self, expected: u64, ready: bool) -> Result<(), Error> {
        self.check(expected)?;
        if self.active.is_some() {
            return Err(Error::Busy);
        }
        self.ready = ready;
        self.revision += 1;
        Ok(())
    }
    pub fn start(&mut self, expected: u64, request_id: String) -> Result<Ticket, Error> {
        self.check(expected)?;
        if self.active.is_some() {
            return Err(Error::Busy);
        }
        if !self.ready {
            return Err(Error::Unavailable);
        }
        if request_id.is_empty() || request_id.len() > 128 {
            return Err(Error::InvalidRequest);
        }
        let ticket = Ticket {
            generation: expected,
            request_id,
        };
        self.active = Some(ticket.clone());
        self.sequence = 0;
        self.revision += 1;
        Ok(ticket)
    }
    pub fn token(&mut self, ticket: &Ticket, sequence: u64) -> Result<(), Error> {
        self.check(ticket.generation)?;
        if self.active.as_ref() != Some(ticket) || sequence != self.sequence + 1 {
            return Err(Error::InvalidRequest);
        }
        self.sequence = sequence;
        Ok(())
    }
    pub fn finish(&mut self, ticket: &Ticket) -> Result<(), Error> {
        self.check(ticket.generation)?;
        if self.active.as_ref() != Some(ticket) {
            return Err(Error::InvalidRequest);
        }
        self.active = None;
        self.revision += 1;
        Ok(())
    }
    // Invalidates output before the caller stops/joins the old helper.
    pub fn reset(&mut self) {
        self.generation = self
            .generation
            .checked_add(1)
            .expect("replace bridge on generation exhaustion");
        self.revision = 0;
        self.active = None;
        self.sequence = 0;
        self.ready = false;
    }
}
