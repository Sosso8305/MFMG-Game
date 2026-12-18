//! Entrées et sorties du moteur : dés et interface joueurs.

use crate::rules::Roll;

/// Source des jets de dés (GoDice, clavier, script de test…).
pub trait Dice {
    /// Jet complet : 2 dés classiques + le dé ★.
    fn roll3(&mut self, player: &str) -> Roll;
    /// Jet à 1 dé (duels, Catin, Héros, Gourgandine…) : valeur de 1 à 6.
    fn roll1(&mut self, player: &str) -> u8;
}

/// Interface avec les joueurs : messages et choix.
pub trait Ui {
    /// Affiche un message.
    fn info(&mut self, msg: &str);
    /// Fait choisir une option. Si `optional`, le joueur peut refuser (`None`).
    fn choose(&mut self, prompt: &str, options: &[String], optional: bool) -> Option<usize>;
    /// Demande un nombre entre `min` et `max`. Si `optional`, `None` = refus.
    fn number(&mut self, prompt: &str, min: u8, max: u8, optional: bool) -> Option<u8>;
    /// Question oui / non (non par défaut).
    fn confirm(&mut self, prompt: &str) -> bool;
    /// Répartit `total` gorgées entre les joueurs (indices dans `players`).
    /// La somme des quantités renvoyées doit valoir `total`.
    fn allocate(&mut self, prompt: &str, total: u32, players: &[String]) -> Vec<(usize, u32)>;
}

/// Tout ce dont le moteur a besoin : des dés et une interface.
pub trait Io: Dice + Ui {}
impl<T: Dice + Ui + ?Sized> Io for T {}
