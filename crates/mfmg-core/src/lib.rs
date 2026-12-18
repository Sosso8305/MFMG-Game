//! « Mon foie est mon glaive » (MFMG) : règles et moteur de partie.
//!
//! - [`rules`] transforme un jet de 3 dés en effets ordonnés.
//! - [`game`] applique ces effets à l'état de la partie (rôles, duels,
//!   interpositions, gorgées…).
//! - [`io`] décrit ce dont le moteur a besoin du monde extérieur : des dés et
//!   des joueurs à qui poser des questions. Le CLI, les tests (et plus tard une
//!   appli) en fournissent chacun une implémentation.

pub mod game;
pub mod io;
pub mod rules;

pub use game::{Game, PlayerId, Player, Stats};
pub use io::{Dice, Io, Ui};
pub use rules::{Effect, Face, Roll, Role, SpecialRole, resolve};
