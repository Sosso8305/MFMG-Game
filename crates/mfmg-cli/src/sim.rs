//! Dés simulés : saisie au clavier, ou tirage au hasard avec Entrée.

use mfmg_core::{Dice, Roll};

use crate::term::ask;

pub struct SimDice {
    rng: fastrand::Rng,
}

impl SimDice {
    pub fn new() -> Self {
        SimDice { rng: fastrand::Rng::new() }
    }

    fn face(&mut self) -> u8 {
        self.rng.u8(1..=6)
    }
}

fn parse_faces(line: &str, count: usize) -> Option<Vec<u8>> {
    let faces: Vec<u8> = line
        .split(|c: char| !c.is_ascii_digit())
        .filter(|t| !t.is_empty())
        .flat_map(|t| {
            // « 352 » est accepté comme « 3 5 2 »
            if t.len() == count && count > 1 {
                t.bytes().map(|b| b - b'0').collect::<Vec<_>>()
            } else {
                t.parse::<u8>().ok().into_iter().collect()
            }
        })
        .collect();
    (faces.len() == count && faces.iter().all(|f| (1..=6).contains(f))).then_some(faces)
}

impl Dice for SimDice {
    fn roll3(&mut self, player: &str) -> Roll {
        loop {
            let line = ask(&format!("[dés] {player}, jet « dé dé ★ » (ex. 3 5 2, Entrée = hasard) : "));
            if line.is_empty() {
                return Roll::new(self.face(), self.face(), self.face()).unwrap();
            }
            match parse_faces(&line, 3) {
                Some(f) => return Roll::new(f[0], f[1], f[2]).unwrap(),
                None => println!("Entrez 3 valeurs de 1 à 6."),
            }
        }
    }

    fn roll1(&mut self, player: &str) -> u8 {
        loop {
            let line = ask(&format!("[dé] {player}, jet à 1 dé (Entrée = hasard) : "));
            if line.is_empty() {
                return self.face();
            }
            match parse_faces(&line, 1) {
                Some(f) => return f[0],
                None => println!("Entrez une valeur de 1 à 6."),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::parse_faces;

    #[test]
    fn saisie_des_faces() {
        assert_eq!(parse_faces("3 5 2", 3), Some(vec![3, 5, 2]));
        assert_eq!(parse_faces("3-5-2", 3), Some(vec![3, 5, 2]));
        assert_eq!(parse_faces("352", 3), Some(vec![3, 5, 2]));
        assert_eq!(parse_faces("3 5", 3), None);
        assert_eq!(parse_faces("3 7 2", 3), None);
        assert_eq!(parse_faces("4", 1), Some(vec![4]));
        assert_eq!(parse_faces("0", 1), None);
    }
}
