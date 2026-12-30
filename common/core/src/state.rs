//! Machine states as plain bytes, lowest byte first.
//!
//! There are no names and no types in the bytes. The writer and the reader of a machine must agree on the order, and a
//! version number at the start says which order it is. This keeps a state small, which the rewind needs: it makes one
//! for each frame.

/// Collects the bytes of a state. The buffer is public so that the rewind can use the same memory again and again.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StateWriter(pub Vec<u8>);

impl StateWriter {
    /// Adds bytes without their number: the reader must know it.
    pub fn bytes(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }

    /// Adds one byte.
    pub fn u8(&mut self, value: u8) {
        self.0.push(value);
    }

    /// Adds two bytes, lowest first.
    pub fn u16(&mut self, value: u16) {
        self.bytes(&value.to_le_bytes());
    }

    /// Adds four bytes, lowest first.
    pub fn u32(&mut self, value: u32) {
        self.bytes(&value.to_le_bytes());
    }

    /// Adds eight bytes, lowest first.
    pub fn u64(&mut self, value: u64) {
        self.bytes(&value.to_le_bytes());
    }
}

/// Why a state is refused. The machine is then unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateError {
    /// The data stops too early or continues after its end.
    Length,
    /// The state belongs to another cartridge, BIOS or version.
    OtherMachine,
    /// A value that the machine can never have.
    Impossible,
}

impl std::fmt::Display for StateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Length => "the state is cut or too long",
            Self::OtherMachine => "the state belongs to another game, BIOS or version",
            Self::Impossible => "the state is damaged",
        })
    }
}

impl std::error::Error for StateError {}

/// Reads untrusted data. Nothing is allocated from a size found inside it.
#[derive(Debug)]
pub struct StateReader<'a>(&'a [u8]);

impl<'a> StateReader<'a> {
    /// Starts at the first byte.
    pub fn new(data: &'a [u8]) -> Self {
        Self(data)
    }

    /// Takes a number of bytes known by the program.
    pub fn array<const N: usize>(&mut self) -> Result<[u8; N], StateError> {
        let (head, tail) = self.0.split_first_chunk().ok_or(StateError::Length)?;
        self.0 = tail;
        Ok(*head)
    }

    /// Takes a number of bytes found in the data. It borrows them, so a size that lies costs nothing.
    pub fn bytes(&mut self, size: usize) -> Result<&'a [u8], StateError> {
        let (head, tail) = self.0.split_at_checked(size).ok_or(StateError::Length)?;
        self.0 = tail;
        Ok(head)
    }

    /// Everything that was not read yet.
    pub fn rest(&mut self) -> &'a [u8] {
        std::mem::take(&mut self.0)
    }

    /// Takes one byte.
    pub fn u8(&mut self) -> Result<u8, StateError> {
        self.array().map(|[value]| value)
    }

    /// Takes two bytes, lowest first.
    pub fn u16(&mut self) -> Result<u16, StateError> {
        self.array().map(u16::from_le_bytes)
    }

    /// Takes four bytes, lowest first.
    pub fn u32(&mut self) -> Result<u32, StateError> {
        self.array().map(u32::from_le_bytes)
    }

    /// Takes eight bytes, lowest first.
    pub fn u64(&mut self) -> Result<u64, StateError> {
        self.array().map(u64::from_le_bytes)
    }

    /// Fails when something is left. A state that is too long belongs to another version, so its start cannot be
    /// trusted.
    pub fn finish(&self) -> Result<(), StateError> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(StateError::Length)
        }
    }
}
