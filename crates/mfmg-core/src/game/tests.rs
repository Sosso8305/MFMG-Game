use std::collections::VecDeque;

use super::*;
use crate::io::{Dice, Ui};

/// Dés et réponses scriptés. Sans réponse prévue : refus / non / tout au dernier joueur.
#[derive(Default)]
struct Script {
    rolls3: VecDeque<(u8, u8, u8)>,
    rolls1: VecDeque<u8>,
    choices: VecDeque<Option<usize>>,
    numbers: VecDeque<Option<u8>>,
    confirms: VecDeque<bool>,
    allocs: VecDeque<Vec<(usize, u32)>>,
    log: Vec<String>,
}

impl Script {
    fn r3(mut self, rolls: &[(u8, u8, u8)]) -> Self {
        self.rolls3.extend(rolls);
        self
    }
    fn r1(mut self, rolls: &[u8]) -> Self {
        self.rolls1.extend(rolls);
        self
    }
}

impl Dice for Script {
    fn roll3(&mut self, _: &str) -> Roll {
        let (a, b, s) = self.rolls3.pop_front().expect("jet à 3 dés non prévu");
        Roll::new(a, b, s).unwrap()
    }
    fn roll1(&mut self, _: &str) -> u8 {
        self.rolls1.pop_front().expect("jet à 1 dé non prévu")
    }
}

impl Ui for Script {
    fn info(&mut self, msg: &str) {
        self.log.push(msg.to_string());
    }
    fn choose(&mut self, _: &str, _: &[String], optional: bool) -> Option<usize> {
        self.choices.pop_front().unwrap_or(if optional { None } else { Some(0) })
    }
    fn number(&mut self, _: &str, min: u8, _: u8, optional: bool) -> Option<u8> {
        self.numbers.pop_front().unwrap_or(if optional { None } else { Some(min) })
    }
    fn confirm(&mut self, _: &str) -> bool {
        self.confirms.pop_front().unwrap_or(false)
    }
    fn allocate(&mut self, _: &str, total: u32, players: &[String]) -> Vec<(usize, u32)> {
        self.allocs.pop_front().unwrap_or(vec![(players.len() - 1, total)])
    }
}

fn game(n: usize) -> Game {
    let names = ["Alice", "Bob", "Chloé", "David"];
    let mut g = Game::new(names[..n].iter().map(|s| s.to_string()).collect()).unwrap();
    g.same_pair_duel = false;
    g
}

fn bues(g: &Game, p: usize) -> u32 {
    g.players()[p].stats.gorgees_bues
}

const A: usize = 0;
const B: usize = 1;
const C: usize = 2;

#[test]
fn noms_valides() {
    assert!(Game::new(vec!["Seul".into()]).is_err());
    assert!(Game::new(vec!["A".into(), "a".into()]).is_err());
    let g = game(3);
    assert_eq!(g.find_player("ch"), Some(C));
    assert_eq!(g.find_player("BOB"), Some(B));
}

#[test]
fn heros_puis_ecuyer_qui_boit_avec_lui() {
    let mut g = game(3);
    // A : 1-1 → Héros ; B : 1-3 → Écuyer ; C : 2-6 ★1 → distribue 2 à A (Héros)
    let mut io = Script::default().r3(&[(1, 1, 2), (1, 3, 4), (2, 6, 1)]);
    io.allocs.push_back(vec![(A, 2)]);
    for _ in 0..3 {
        g.play_turn(&mut io);
    }
    assert_eq!(g.holder(Role::Hero), Some(A));
    assert_eq!(g.holder(Role::Squire), Some(B));
    assert_eq!(bues(&g, A), 2);
    assert_eq!(bues(&g, B), 2);
    assert_eq!(g.players()[C].stats.gorgees_distribuees, 2);
}

#[test]
fn rejouer_son_propre_role_ne_fait_rien_et_boit_la_mise() {
    let mut g = game(2);
    let mut io = Script::default().r3(&[(1, 2, 3), (2, 6, 1), (2, 1, 5)]);
    io.allocs.push_back(vec![(B, 2)]);
    for _ in 0..3 {
        g.play_turn(&mut io);
    }
    assert_eq!(g.holder(Role::Oracle), Some(A));
    assert_eq!(bues(&g, A), 5);
}

#[test]
fn dragon_qui_refait_5_6_boit_la_mise_et_distribue_5() {
    let mut g = game(2);
    let mut io = Script::default().r3(&[(5, 6, 1), (2, 6, 1), (6, 5, 3)]);
    io.allocs.extend([vec![(B, 5)], vec![(B, 2)], vec![(B, 5)]]);
    for _ in 0..3 {
        g.play_turn(&mut io);
    }
    assert_eq!(bues(&g, A), 3);
    assert_eq!(g.players()[A].stats.gorgees_distribuees, 10);
}

#[test]
fn apprenti_recopie_aussi_l_ecuyer() {
    let mut g = game(4);
    // A Héros, B Écuyer, C 3-3-3 Apprenti. D distribue 2 au Héros :
    // A 2, B 2 (Écuyer), C 2 (copie A) + 2 (copie B).
    let mut io = Script::default().r3(&[(1, 1, 2), (1, 3, 2), (3, 3, 3), (2, 6, 1)]);
    io.allocs.push_back(vec![(A, 2)]);
    for _ in 0..4 {
        g.play_turn(&mut io);
    }
    assert_eq!((bues(&g, A), bues(&g, B), bues(&g, C)), (2, 2, 4));
}

#[test]
fn apprenti_qui_est_heros_la_chaine_s_arrete() {
    let mut g = game(3);
    // A Héros, B Écuyer, A 3-3-3 Apprenti (et toujours Héros). C fait 2-6 → 2 à C lui-même :
    // A copie C (2) → B suit le Héros (2) → A copie B (2) ; l'Écuyer ne suit qu'une fois.
    let mut io = Script::default().r3(&[(1, 1, 2), (1, 3, 2), (2, 4, 1), (3, 3, 3), (1, 2, 1), (2, 6, 1)]);
    io.allocs.push_back(vec![(C, 2)]);
    for _ in 0..4 {
        g.play_turn(&mut io);
    }
    let avant = (bues(&g, A), bues(&g, B));
    g.play_turn(&mut io); // B : Oracle
    g.play_turn(&mut io); // C distribue 2 à lui-même
    assert_eq!(g.special_holder(SpecialRole::Apprentice), Some(A));
    assert_eq!((bues(&g, A) - avant.0, bues(&g, B) - avant.1), (4, 2));
}

#[test]
fn duel_de_role_le_perdant_boit_la_difference() {
    let mut g = game(2);
    // A Héros, B fait 2-2 → duel : A 2, B 5 → B Héros, A boit 3
    let mut io = Script::default().r3(&[(1, 1, 3), (2, 2, 3)]).r1(&[5, 2]);
    g.play_turn(&mut io);
    g.play_turn(&mut io);
    assert_eq!(g.holder(Role::Hero), Some(B));
    assert_eq!(bues(&g, A), 3);
    assert_eq!(g.players()[B].stats.duels_gagnes, 1);
}

#[test]
fn duel_egalite_multiplie() {
    let mut g = game(2);
    // B conteste : égalité 4-4, puis B 5 contre A 6 : différence 1 × 2
    let mut io = Script::default().r3(&[(3, 5, 1), (5, 3, 1)]).r1(&[4, 4, 5, 6]);
    g.play_turn(&mut io);
    g.play_turn(&mut io);
    assert_eq!(g.holder(Role::Innkeeper), Some(A));
    // Duel d'Aubergiste : en sec
    assert_eq!(g.players()[A].stats.gorgees_en_sec, 0);
    assert_eq!(g.players()[B].stats.gorgees_en_sec, 2);
}

#[test]
fn duel_de_dieu_fois_mise() {
    let mut g = game(2);
    // A Dieu (4-4), B 5-5 ★3 : B 1, A 4 → B boit 3 × 3 = 9
    let mut io = Script::default().r3(&[(4, 4, 1), (5, 5, 3)]).r1(&[1, 4]);
    g.play_turn(&mut io);
    g.play_turn(&mut io);
    assert_eq!(g.holder(Role::God), Some(A));
    assert_eq!(bues(&g, B), 9);
}

#[test]
fn dieu_incontestable_prend_le_role_et_distribue_6() {
    let mut g = game(2);
    let mut io = Script::default().r3(&[(4, 4, 1), (6, 6, 2)]);
    io.allocs.push_back(vec![(A, 6)]);
    g.play_turn(&mut io);
    g.play_turn(&mut io);
    assert_eq!(g.holder(Role::God), Some(B));
    assert_eq!(bues(&g, A), 6);
}

#[test]
fn dieu_perd_heros_et_ecuyer_promu() {
    let mut g = game(3);
    // A Héros, B Écuyer, puis A fait 4-4 → Dieu, perd Héros → B Héros
    let mut io = Script::default().r3(&[(1, 1, 2), (1, 3, 2), (2, 4, 1), (4, 4, 1)]);
    for _ in 0..4 {
        g.play_turn(&mut io);
    }
    assert_eq!(g.holder(Role::God), Some(A));
    assert_eq!(g.holder(Role::Hero), Some(B));
    assert_eq!(g.holder(Role::Squire), None);
}

#[test]
fn refus_de_role_boit_mise() {
    let mut g = game(2);
    // Princesse sans Héros → boit ★4 ; Écuyer sans Héros → boit ★2
    let mut io = Script::default().r3(&[(4, 5, 4), (1, 3, 2)]);
    g.play_turn(&mut io);
    g.play_turn(&mut io);
    assert_eq!(g.holder(Role::Princess), None);
    assert_eq!(bues(&g, A), 4);
    assert_eq!(bues(&g, B), 2);
}

#[test]
fn attaque_heros_gagne_dieu_boit() {
    let mut g = game(3);
    // A Dieu, B Héros, C fait 2-5 ★4 → B fait 6 → A boit 4
    let mut io = Script::default().r3(&[(5, 5, 1), (2, 2, 1), (2, 5, 4)]).r1(&[6]);
    for _ in 0..3 {
        g.play_turn(&mut io);
    }
    assert_eq!(bues(&g, A), 4);
}

#[test]
fn attaque_heros_foudroye() {
    let mut g = game(3);
    let mut io = Script::default().r3(&[(5, 5, 1), (2, 2, 1), (3, 4, 2)]).r1(&[1]);
    io.allocs.push_back(vec![(C, 2)]);
    for _ in 0..3 {
        g.play_turn(&mut io);
    }
    assert_eq!(g.holder(Role::Hero), None);
    assert_eq!(g.players()[B].stats.culs_secs, 1);
    assert_eq!(bues(&g, C), 2);
}

#[test]
fn attaque_catin_fait_1_dieu_boit() {
    let mut g = game(3);
    let mut io = Script::default().r3(&[(5, 5, 1), (1, 4, 1), (3, 4, 5)]).r1(&[1]);
    for _ in 0..3 {
        g.play_turn(&mut io);
    }
    assert_eq!(bues(&g, A), 5);
}

#[test]
fn attaque_oracle_devie_le_de() {
    let mut g = game(4);
    // A Dieu, B Héros, C Oracle ; D fait 2-5 ★2. Héros fait 5, Oracle prédit 6 → 6 : Dieu boit 2,
    // et l'Oracle distribue 6 (tout à D par défaut).
    let mut io = Script::default().r3(&[(5, 5, 1), (1, 1, 2), (1, 2, 1), (2, 5, 2)]).r1(&[5]);
    io.numbers.push_back(Some(6));
    for _ in 0..4 {
        g.play_turn(&mut io);
    }
    assert_eq!(bues(&g, A), 2);
    assert_eq!(g.players()[C].stats.gorgees_distribuees, 6);
}

#[test]
fn attaque_sans_dieu_duel_mise_fixe() {
    let mut g = game(3);
    // Pas de Dieu : A et C se défient, A 2 C 5 → A boit ★3
    let mut io = Script::default().r3(&[(2, 5, 3)]).r1(&[2, 5]);
    io.choices.extend([Some(0), Some(1)]); // A, puis C parmi [Bob, Chloé]
    g.play_turn(&mut io);
    assert_eq!(bues(&g, A), 3);
    assert_eq!(bues(&g, C), 0);
}

#[test]
fn fete_de_village() {
    let mut g = game(3);
    let mut io = Script::default().r3(&[(2, 4, 3)]);
    g.play_turn(&mut io);
    assert!((0..3).all(|p| bues(&g, p) == 3));
}

#[test]
fn meme_jet_consecutif_duel_et_desactivation() {
    let mut g = game(2);
    g.same_pair_duel = true;
    let mut io = Script::default().r3(&[(2, 6, 1), (6, 2, 1)]).r1(&[3, 6]);
    io.allocs.extend([vec![(B, 2)], vec![(A, 2)]]);
    g.play_turn(&mut io);
    g.play_turn(&mut io);
    // Duel : A 3, B 6 → A boit 3, puis reçoit 2 de B
    assert_eq!(bues(&g, A), 5);

    let mut g = game(2);
    let mut io = Script::default().r3(&[(2, 6, 1), (6, 2, 1)]);
    io.allocs.extend([vec![(B, 2)], vec![(A, 2)]]);
    g.play_turn(&mut io);
    g.play_turn(&mut io);
    assert_eq!(bues(&g, A), 2);
}

#[test]
fn prisonnier_boit_les_3_et_sort_avec_3_x() {
    let mut g = game(2);
    // A 2-3 ★1 : entre (★1). B 3-6 ★3 : A boit 2 (deux 3), B distribue 3 à A.
    // A 3-5 ★2 : boit 1 (un 3), sort (★2), devient Aubergiste.
    let mut io = Script::default().r3(&[(2, 3, 1), (3, 6, 3), (3, 5, 2)]);
    io.allocs.push_back(vec![(A, 3)]);
    g.play_turn(&mut io);
    assert_eq!(g.holder(Role::Prisoner), Some(A));
    assert_eq!(bues(&g, A), 1);
    g.play_turn(&mut io);
    assert_eq!(bues(&g, A), 6);
    g.play_turn(&mut io);
    assert_eq!(g.holder(Role::Prisoner), None);
    assert_eq!(g.holder(Role::Innkeeper), Some(A));
    assert_eq!(bues(&g, A), 9);
}

#[test]
fn prisonnier_qui_refait_2_3_sort_et_rentre_en_buvant_deux_fois_la_mise() {
    let mut g = game(2);
    // A 2-3 ★1 : entre (★1). B 1-2 : Oracle. A 2-3 ★4 : boit 1 (le 3), sort (★4), rentre (★4).
    let mut io = Script::default().r3(&[(2, 3, 1), (1, 2, 1), (3, 2, 4)]);
    for _ in 0..3 {
        g.play_turn(&mut io);
    }
    assert_eq!(g.holder(Role::Prisoner), Some(A));
    assert_eq!(bues(&g, A), 1 + 1 + 4 + 4);
}

#[test]
fn demon_distribue_puis_devient_dieu_sans_duel() {
    let mut g = game(2);
    // A Dieu ; B 6-6-6 → Démon, distribue 6 ; A 2-4 ★1 fête ; B devient Dieu au début de son tour.
    let mut io = Script::default().r3(&[(4, 4, 1), (6, 6, 6), (2, 4, 1), (1, 2, 1)]);
    io.allocs.push_back(vec![(A, 6)]);
    g.play_turn(&mut io);
    g.play_turn(&mut io);
    assert_eq!(g.special_holder(SpecialRole::Demon), Some(B));
    assert_eq!(bues(&g, A), 6);
    g.play_turn(&mut io);
    g.play_turn(&mut io);
    assert_eq!(g.holder(Role::God), Some(B));
    assert_eq!(g.special_holder(SpecialRole::Demon), None);
}

#[test]
fn apprenti_boit_avec_les_autres() {
    let mut g = game(3);
    let mut io = Script::default().r3(&[(3, 3, 3), (2, 4, 2)]);
    g.play_turn(&mut io);
    g.play_turn(&mut io);
    // Fête ★2 : A boit 2 + 2 (B) + 2 (C)
    assert_eq!(bues(&g, A), 6);
}

#[test]
fn gourgandine_contre_distribution() {
    let mut g = game(2);
    // A 4-4-4 Gourgandine ; B 3-6 → distribue 3 ; A fait 1 → B boit 6
    let mut io = Script::default().r3(&[(4, 4, 4), (3, 6, 1)]).r1(&[1]);
    g.play_turn(&mut io);
    g.play_turn(&mut io);
    assert_eq!(bues(&g, B), 6);
    assert_eq!(bues(&g, A), 0);
}

#[test]
fn dragon_souffle() {
    let mut g = game(3);
    // A Dragon (5-6 ★1, distribue 5 à C). B fait 2-4 ★4 : A souffle vers B : B 3, C 2, A 1.
    let mut io = Script::default().r3(&[(5, 6, 1), (2, 4, 4)]);
    io.allocs.push_back(vec![(C, 5)]);
    io.choices.push_back(Some(0));
    g.play_turn(&mut io);
    g.play_turn(&mut io);
    assert_eq!(bues(&g, A), 1);
    assert_eq!(bues(&g, B), 4 + 3);
    assert_eq!(bues(&g, C), 5 + 4 + 2);
}

#[test]
fn catin_trinque() {
    let mut g = game(3);
    let mut io = Script::default().r3(&[(1, 4, 1), (4, 4, 1)]);
    g.play_turn(&mut io);
    g.play_turn(&mut io);
    assert_eq!(g.toast(B, &mut io), Err("le rôle de Catin ne peut pas passer à Dieu".into()));
    assert!(g.toast(C, &mut io).is_ok());
    assert_eq!(g.holder(Role::Courtesan), Some(C));
}

#[test]
fn devin_modifie_un_de() {
    let mut g = game(2);
    // A 2-2-2 Devin. B fait 2-5 (attaque) ; le Devin passe le dé 2 de 5 à 6 → 2-6 : distribue 2.
    let mut io = Script::default().r3(&[(2, 2, 2), (2, 5, 1)]);
    // options : dé1 2→3, dé1 2→1, dé2 5→6, …
    io.choices.push_back(Some(2));
    g.play_turn(&mut io);
    g.play_turn(&mut io);
    assert_eq!(g.players()[B].stats.gorgees_distribuees, 2);
}
