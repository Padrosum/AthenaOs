use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    NotFound,
    Exists,
    NotDir,
    IsDir,
    NotEmpty,
    Invalid,
    /// Kalıcı diske yazılamadı.
    Disk,
    NoMem,
    /// Yalnız çekirdeğin açabildiği dosya.
    Gizli,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Error::NotFound => "file not found",
            Error::Exists => "already exists",
            Error::NotDir => "not a directory",
            Error::IsDir => "is a directory",
            Error::NotEmpty => "directory not empty",
            Error::Invalid => "invalid operation",
            Error::Disk => "disk error",
            Error::NoMem => "out of memory",
            Error::Gizli => "dosya programlara kapalı",
        })
    }
}

pub type Result<T> = core::result::Result<T, Error>;

pub trait Read {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize>;
}

pub trait Write {
    fn write(&mut self, buf: &[u8]) -> Result<usize>;
    fn flush(&mut self) -> Result<()> {
        Ok(())
    }
    fn write_fmt(&mut self, args: fmt::Arguments<'_>) -> Result<()> {
        self.write(alloc::format!("{args}").as_bytes()).map(|_| ())
    }
}

pub struct Stdout;
pub fn stdout() -> Stdout {
    Stdout
}
impl Write for Stdout {
    fn write(&mut self, buf: &[u8]) -> Result<usize> {
        (crate::hal::get().write)(&String::from_utf8_lossy(buf));
        Ok(buf.len())
    }
}

pub struct Sink;
pub fn sink() -> Sink {
    Sink
}
impl Write for Sink {
    fn write(&mut self, buf: &[u8]) -> Result<usize> {
        Ok(buf.len())
    }
}

/// Klavyeden satır satır okur, fazlasını sonraki okumaya saklar.
pub struct Stdin(Cursor<Vec<u8>>);
pub fn stdin() -> Stdin {
    Stdin(Cursor::new(Vec::new()))
}
impl Read for Stdin {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        if self.0.at_end() {
            match (crate::hal::get().read_line)() {
                Some(l) => self.0 = Cursor::new(l.into_bytes()),
                None => return Ok(0),
            }
        }
        self.0.read(buf)
    }
}

pub struct Cursor<T> {
    data: T,
    pos: usize,
}
impl Cursor<Vec<u8>> {
    pub fn new(data: Vec<u8>) -> Self {
        Self { data, pos: 0 }
    }
    fn at_end(&self) -> bool {
        self.pos >= self.data.len()
    }
}
impl Read for Cursor<Vec<u8>> {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        let n = buf.len().min(self.data.len() - self.pos);
        buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}
