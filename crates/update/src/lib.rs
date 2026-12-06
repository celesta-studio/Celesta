//! Finds out whether a newer Celesta has been released.
//!
//! It asks GitHub's API for the releases of `celesta-studio/Celesta`
//! ([`RELEASES_URL`], or `CELESTA_UPDATE_URL` when set) with no token and no
//! cookie; the only things GitHub learns are the address the request comes
//! from and the `User-Agent`, `Celesta/<version>`. Only builds made as
//! release packages ask at all: their packaging sets `CELESTA_UPDATE_KIND`
//! when they are compiled ([`install_kind`]).

mod check;
mod kind;
mod release;
mod state;

pub use check::*;
pub use kind::*;
pub use release::*;
pub use state::*;
