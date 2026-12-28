//! İşletim sistemi çağrılarının adları ve hedefe göre numaraları (öneri 041).
//!
//! Üretici numara değil ad yazar; numaralar çekirdeğin başlıklarındandır. Yalnız her işlemcide bulunan çağrılar kullanılır: `open`,
//! `stat`, `rename`, `poll` gibi eskilerin yerine klasöre göreli olanlar (`openat`…), yolları `HERE`den başlar.

use super::yazmac::{self, RegSet};

/// `AT_FDCWD`: yol, çalışılan klasörden başlar.
pub const HERE: i64 = -100;
/// `struct stat`: sözcük sayısı (ikisine de yeter). Boy her ikisinde 48., değişme zamanı 88. bayttadır.
pub const STAT_WORDS: u32 = 18;

/// Üretilen programın işlemcisi.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    X86,
    Arm,
    /// x86-64 Windows (`windows.rs`): çağrı numarası yoktur, aşağıdaki sayılar kullanılmaz.
    Windows,
}

impl Target {
    pub fn regs(self) -> &'static RegSet {
        if self == Target::Arm { &yazmac::ARM } else { &yazmac::X86 }
    }

    /// `O_DIRECTORY`: yalnız klasör açılır.
    pub fn directory(self) -> i64 {
        if self == Target::X86 { 0x10000 } else { 0x4000 }
    }

    /// `O_NOFOLLOW`: son parça bağlantıysa açılmaz. x86-64'ün sayısı arm64'te etkisiz bir bayraktır: karışırsa bağlantı izlenir.
    pub fn no_follow(self) -> i64 {
        if self == Target::X86 { 0x20000 } else { 0x8000 }
    }

    /// `struct stat` içinde erişim kipinin yeri.
    pub fn stat_mode(self) -> i32 {
        if self == Target::X86 { 24 } else { 16 }
    }
}

macro_rules! calls {
    ($($name:ident = $x86:literal, $arm:literal;)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Sys { $($name),* }

        impl Sys {
            pub fn x86(self) -> i64 {
                match self { $(Sys::$name => $x86),* }
            }

            pub fn arm(self) -> i64 {
                match self { $(Sys::$name => $arm),* }
            }
        }
    };
}

calls! {
    Read = 0, 63;
    Write = 1, 64;
    Close = 3, 57;
    Fstat = 5, 80;
    Mmap = 9, 222;
    RtSigaction = 13, 134;
    Ioctl = 16, 29;
    Pread = 17, 67;
    Pwrite = 18, 68;
    Nanosleep = 35, 101;
    Socket = 41, 198;
    Connect = 42, 203;
    Sendto = 44, 206;
    Recvfrom = 45, 207;
    Shutdown = 48, 210;
    Bind = 49, 200;
    Listen = 50, 201;
    Getsockname = 51, 204;
    Setsockopt = 54, 208;
    Getsockopt = 55, 209;
    Execve = 59, 221;
    Wait4 = 61, 260;
    Kill = 62, 129;
    Fcntl = 72, 25;
    Flock = 73, 32;
    Fsync = 74, 82;
    Ftruncate = 77, 46;
    Getcwd = 79, 17;
    Chdir = 80, 49;
    Fchmod = 91, 52;
    Setpgid = 109, 154;
    Prctl = 157, 167;
    Gettid = 186, 178;
    Futex = 202, 98;
    Getdents = 217, 61;
    ClockGettime = 228, 113;
    Openat = 257, 56;
    Mkdirat = 258, 34;
    Fstatat = 262, 79;
    Unlinkat = 263, 35;
    Fchmodat = 268, 53;
    Ppoll = 271, 73;
    Accept4 = 288, 242;
    Dup3 = 292, 24;
    Pipe2 = 293, 59;
    Renameat2 = 316, 276;
    Getrandom = 318, 278;
    MemfdCreate = 319, 279;
}
