//! Table des jets de « Mon foie est mon glaive » (MFMG).
//!
//! Ce module ne fait qu'une chose : transformer un jet de 3 dés
//! (2 dés classiques + 1 dé ★) en une liste ordonnée d'effets.
//! Tout ce qui dépend de l'état de la partie (qui est Dieu, duels,
//! Prisonnier qui boit sur les 3, interpositions…) est géré plus haut,
//! par le moteur, qui consomme ces effets dans l'ordre.

use std::fmt;

/// Face d'un dé à 6 faces (1 à 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Face(u8);

impl Face {
    pub fn new(v: u8) -> Result<Self, InvalidFace> {
        if (1..=6).contains(&v) {
            Ok(Face(v))
        } else {
            Err(InvalidFace(v))
        }
    }
    pub fn value(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidFace(pub u8);

impl fmt::Display for InvalidFace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "valeur de dé invalide : {} (attendu 1 à 6)", self.0)
    }
}
impl std::error::Error for InvalidFace {}

/// Un jet complet : deux dés classiques et le dé ★ (gorgées mises en jeu).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Roll {
    pub a: Face,
    pub b: Face,
    pub star: Face,
}

impl Roll {
    pub fn new(a: u8, b: u8, star: u8) -> Result<Self, InvalidFace> {
        Ok(Roll {
            a: Face::new(a)?,
            b: Face::new(b)?,
            star: Face::new(star)?,
        })
    }

    /// Les deux dés classiques triés (petit, grand) : l'ordre ne compte pas.
    pub fn pair(&self) -> (u8, u8) {
        let (x, y) = (self.a.value(), self.b.value());
        (x.min(y), x.max(y))
    }

    /// Nombre de gorgées mises en jeu (★).
    pub fn stake(&self) -> u8 {
        self.star.value()
    }

    pub fn is_triple(&self) -> bool {
        self.a == self.b && self.b == self.star
    }
}

/// Rôles obtenus avec les 2 dés classiques.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    Hero,
    God,
    Oracle,
    Squire,
    Prisoner,
    Courtesan, // Catin
    Innkeeper, // Aubergiste
    Princess,
    Dragon,
}

/// Rôles spéciaux obtenus sur un brelan (durée : jusqu'au prochain tour du détenteur).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpecialRole {
    Tramp,      // Clochard      1-1-1
    Seer,       // Devin         2-2-2
    Apprentice, // Apprenti      3-3-3
    Harlot,     // Gourgandine   4-4-4
    Empress,    // Impératrice   5-5-5
    Demon,      // Démon         6-6-6
}

impl SpecialRole {
    /// Rôle que le détenteur prend au début de son tour suivant
    /// (les conditions éventuelles sont vérifiées par le moteur).
    pub fn becomes(self) -> Role {
        match self {
            SpecialRole::Tramp => Role::Hero,
            SpecialRole::Seer => Role::Oracle,
            SpecialRole::Apprentice => Role::Squire,
            SpecialRole::Harlot => Role::Courtesan,
            SpecialRole::Empress => Role::Princess,
            SpecialRole::Demon => Role::God,
        }
    }
}

/// Effet produit par un jet, à appliquer dans l'ordre par le moteur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// Le lanceur prend un rôle. `contestable` : un duel est possible
    /// si le rôle est déjà attribué (faux uniquement pour Dieu incontesté).
    TakeRole { role: Role, contestable: bool },
    /// Le lanceur prend un rôle spécial (brelan).
    TakeSpecialRole(SpecialRole),
    /// Le lanceur distribue n gorgées.
    Distribute(u8),
    /// Dieu attaque le village, avec ★ gorgées en jeu.
    VillageAttack { stake: u8 },
    /// Fête de village : tout le monde boit ★.
    VillageParty { stake: u8 },
    /// Le jet ne fait rien : le lanceur boit 1 gorgée.
    NothingDrinkOne,
}

/// Résout un jet en liste ordonnée d'effets.
pub fn resolve(roll: &Roll) -> Vec<Effect> {
    use Effect::*;
    use Role::*;

    let stake = roll.stake();

    // Un brelan donne uniquement le rôle spécial (pas l'effet du double) :
    // au début de son prochain tour, le détenteur récupère le rôle associé,
    // en le prenant à son titulaire actuel s'il est déjà attribué (sans duel).
    if roll.is_triple() {
        let special = match roll.star.value() {
            1 => SpecialRole::Tramp,
            2 => SpecialRole::Seer,
            3 => SpecialRole::Apprentice,
            4 => SpecialRole::Harlot,
            5 => SpecialRole::Empress,
            _ => SpecialRole::Demon,
        };
        return vec![TakeSpecialRole(special)];
    }

    let take = |role| TakeRole { role, contestable: true };

    match roll.pair() {
        // Doubles
        (1, 1) | (2, 2) | (3, 3) => vec![take(Hero)],
        (4, 4) | (5, 5) => vec![take(God)],
        (6, 6) => vec![
            TakeRole { role: God, contestable: false },
            Distribute(6),
        ],
        // Rôles
        (1, 2) => vec![take(Oracle)],
        (1, 3) => vec![take(Squire)],
        (2, 3) => vec![take(Prisoner)],
        (1, 4) => vec![take(Courtesan)],
        (3, 5) => vec![take(Innkeeper)],
        (4, 5) => vec![take(Princess)],
        (5, 6) => vec![take(Dragon), Distribute(5)],
        // Fête de village
        (2, 4) | (1, 5) => vec![VillageParty { stake }],
        // 6-X + somme 7 : distribue 1 puis attaque
        (1, 6) => vec![Distribute(1), VillageAttack { stake }],
        // Somme 7
        (2, 5) | (3, 4) => vec![VillageAttack { stake }],
        // 6-X
        (x, 6) => vec![Distribute(x)],
        // Ne devrait pas arriver : toutes les paires sont couvertes ci-dessus.
        _ => vec![NothingDrinkOne],
    }
}

impl Role {
    /// Tous les rôles, dans l'ordre d'affichage.
    pub const ALL: [Role; 9] = [
        Role::God,
        Role::Hero,
        Role::Squire,
        Role::Oracle,
        Role::Princess,
        Role::Courtesan,
        Role::Innkeeper,
        Role::Dragon,
        Role::Prisoner,
    ];

    /// Nom français du rôle.
    pub fn name(self) -> &'static str {
        match self {
            Role::Hero => "Héros",
            Role::God => "Dieu",
            Role::Oracle => "Oracle",
            Role::Squire => "Écuyer",
            Role::Prisoner => "Prisonnier",
            Role::Courtesan => "Catin",
            Role::Innkeeper => "Aubergiste",
            Role::Princess => "Princesse",
            Role::Dragon => "Dragon",
        }
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl SpecialRole {
    /// Tous les rôles spéciaux, du brelan de 1 au brelan de 6.
    pub const ALL: [SpecialRole; 6] = [
        SpecialRole::Tramp,
        SpecialRole::Seer,
        SpecialRole::Apprentice,
        SpecialRole::Harlot,
        SpecialRole::Empress,
        SpecialRole::Demon,
    ];

    /// Nom français du rôle spécial.
    pub fn name(self) -> &'static str {
        match self {
            SpecialRole::Tramp => "Clochard",
            SpecialRole::Seer => "Devin",
            SpecialRole::Apprentice => "Apprenti",
            SpecialRole::Harlot => "Gourgandine",
            SpecialRole::Empress => "Impératrice",
            SpecialRole::Demon => "Démon",
        }
    }
}

impl fmt::Display for SpecialRole {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl fmt::Display for Roll {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{} ★{}", self.a.value(), self.b.value(), self.star.value())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Effect::*;
    use Role::*;

    fn r(a: u8, b: u8, s: u8) -> Vec<Effect> {
        resolve(&Roll::new(a, b, s).unwrap())
    }
    fn take(role: Role) -> Effect {
        TakeRole { role, contestable: true }
    }

    #[test]
    fn faces_invalides_refusees() {
        assert!(Roll::new(0, 1, 1).is_err());
        assert!(Roll::new(1, 7, 1).is_err());
    }

    #[test]
    fn ordre_des_des_classiques_indifferent() {
        for a in 1..=6 {
            for b in 1..=6 {
                for s in 1..=6 {
                    if a == b && b == s {
                        continue;
                    }
                    assert_eq!(r(a, b, s), r(b, a, s), "jet {a}-{b} ★{s}");
                }
            }
        }
    }

    #[test]
    fn doubles() {
        for d in 1..=3 {
            assert_eq!(r(d, d, if d == 1 { 2 } else { 1 }), vec![take(Hero)]);
        }
        assert_eq!(r(4, 4, 1), vec![take(God)]);
        assert_eq!(r(5, 5, 1), vec![take(God)]);
        assert_eq!(
            r(6, 6, 1),
            vec![TakeRole { role: God, contestable: false }, Distribute(6)]
        );
    }

    #[test]
    fn roles() {
        assert_eq!(r(1, 2, 3), vec![take(Oracle)]);
        assert_eq!(r(1, 3, 3), vec![take(Squire)]);
        assert_eq!(r(2, 3, 3), vec![take(Prisoner)]);
        assert_eq!(r(1, 4, 3), vec![take(Courtesan)]);
        assert_eq!(r(3, 5, 3), vec![take(Innkeeper)]);
        assert_eq!(r(4, 5, 3), vec![take(Princess)]);
        assert_eq!(r(5, 6, 3), vec![take(Dragon), Distribute(5)]);
    }

    #[test]
    fn evenements() {
        assert_eq!(r(2, 4, 3), vec![VillageParty { stake: 3 }]);
        assert_eq!(r(1, 5, 4), vec![VillageParty { stake: 4 }]);
        assert_eq!(r(2, 5, 2), vec![VillageAttack { stake: 2 }]);
        assert_eq!(r(3, 4, 6), vec![VillageAttack { stake: 6 }]);
        assert_eq!(
            r(1, 6, 5),
            vec![Distribute(1), VillageAttack { stake: 5 }]
        );
    }

    #[test]
    fn six_x_distribue() {
        assert_eq!(r(2, 6, 1), vec![Distribute(2)]);
        assert_eq!(r(3, 6, 1), vec![Distribute(3)]);
        assert_eq!(r(4, 6, 1), vec![Distribute(4)]);
    }

    #[test]
    fn brelans() {
        assert_eq!(r(1, 1, 1), vec![TakeSpecialRole(SpecialRole::Tramp)]);
        assert_eq!(r(2, 2, 2), vec![TakeSpecialRole(SpecialRole::Seer)]);
        assert_eq!(r(3, 3, 3), vec![TakeSpecialRole(SpecialRole::Apprentice)]);
        assert_eq!(r(4, 4, 4), vec![TakeSpecialRole(SpecialRole::Harlot)]);
        assert_eq!(r(5, 5, 5), vec![TakeSpecialRole(SpecialRole::Empress)]);
        assert_eq!(r(6, 6, 6), vec![TakeSpecialRole(SpecialRole::Demon)]);
        assert_eq!(SpecialRole::Demon.becomes(), God);
    }

    #[test]
    fn aucun_jet_ne_tombe_dans_le_cas_par_defaut() {
        for a in 1..=6 {
            for b in 1..=6 {
                for s in 1..=6 {
                    assert_ne!(r(a, b, s), vec![NothingDrinkOne], "jet {a}-{b} ★{s}");
                }
            }
        }
    }
}
