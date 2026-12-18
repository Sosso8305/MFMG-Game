//! Moteur de partie : applique les effets d'un jet à l'état de la partie.
//!
//! Les choix d'interprétation des règles sont listés dans le README du dépôt.

use std::collections::HashMap;

use serde::Serialize;

use crate::io::Io;
use crate::rules::{Effect, Roll, Role, SpecialRole, resolve};

/// Indice d'un joueur dans l'ordre de jeu (sens horaire).
pub type PlayerId = usize;

/// Statistiques d'un joueur, comptabilisées sans confirmation.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Stats {
    pub gorgees_bues: u32,
    pub gorgees_distribuees: u32,
    pub culs_secs: u32,
    pub gorgees_en_sec: u32,
    pub roles_obtenus: u32,
    pub duels_gagnes: u32,
    pub duels_perdus: u32,
    pub jets: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct Player {
    pub name: String,
    pub stats: Stats,
}

/// Ce que boit le perdant d'un duel.
#[derive(Debug, Clone, Copy)]
enum Penalty {
    /// La différence des dés, multipliée par `factor` (★ pour le duel de Dieu).
    Difference { factor: u32 },
    /// Un nombre fixe de gorgées (attaque du village sans Dieu).
    Fixed(u32),
}

pub struct Game {
    players: Vec<Player>,
    roles: HashMap<Role, PlayerId>,
    specials: HashMap<SpecialRole, PlayerId>,
    current: PlayerId,
    /// ★ du jet en cours.
    stake: u32,
    /// Dernier jet : qui l'a fait et sa paire de dés classiques.
    last_pair: Option<(PlayerId, (u8, u8))>,
    /// Règle « deux joueurs consécutifs font le même jet → duel ».
    pub same_pair_duel: bool,
    turn: u32,
}

impl Game {
    /// Crée une partie. Les joueurs sont donnés dans l'ordre de jeu (sens horaire).
    pub fn new(names: Vec<String>) -> Result<Self, String> {
        let names: Vec<String> = names.into_iter().map(|n| n.trim().to_string()).collect();
        if names.len() < 2 {
            return Err("il faut au moins 2 joueurs".into());
        }
        if names.iter().any(|n| n.is_empty()) {
            return Err("un nom de joueur est vide".into());
        }
        for (i, n) in names.iter().enumerate() {
            if names[..i].iter().any(|m| m.eq_ignore_ascii_case(n)) {
                return Err(format!("le nom « {n} » est en double"));
            }
        }
        Ok(Game {
            players: names
                .into_iter()
                .map(|name| Player { name, stats: Stats::default() })
                .collect(),
            roles: HashMap::new(),
            specials: HashMap::new(),
            current: 0,
            stake: 1,
            last_pair: None,
            same_pair_duel: true,
            turn: 0,
        })
    }

    // ---------------------------------------------------------------- lecture

    pub fn players(&self) -> &[Player] {
        &self.players
    }

    pub fn names(&self) -> Vec<String> {
        self.players.iter().map(|p| p.name.clone()).collect()
    }

    /// Joueur dont c'est le tour.
    pub fn current(&self) -> PlayerId {
        self.current
    }

    pub fn turn(&self) -> u32 {
        self.turn
    }

    pub fn holder(&self, role: Role) -> Option<PlayerId> {
        self.roles.get(&role).copied()
    }

    pub fn special_holder(&self, role: SpecialRole) -> Option<PlayerId> {
        self.specials.get(&role).copied()
    }

    fn is(&self, p: PlayerId, role: Role) -> bool {
        self.holder(role) == Some(p)
    }

    /// Rôles (et rôles spéciaux) détenus par un joueur.
    pub fn roles_of(&self, p: PlayerId) -> Vec<&'static str> {
        let mut out: Vec<&'static str> =
            Role::ALL.iter().filter(|r| self.is(p, **r)).map(|r| r.name()).collect();
        out.extend(
            SpecialRole::ALL
                .iter()
                .filter(|s| self.special_holder(**s) == Some(p))
                .map(|s| s.name()),
        );
        out
    }

    /// Cherche un joueur par son nom (casse ignorée), ou par un début de nom unique.
    pub fn find_player(&self, query: &str) -> Option<PlayerId> {
        find_by_name(&self.names(), query)
    }

    fn name(&self, p: PlayerId) -> String {
        self.players[p].name.clone()
    }

    // ------------------------------------------------------------ commandes

    /// Catin : « J'ai trinqué avec… » — transmet le rôle (sauf à Dieu).
    pub fn toast(&mut self, target: PlayerId, io: &mut dyn Io) -> Result<(), String> {
        let c = self.holder(Role::Courtesan).ok_or("personne n'est Catin")?;
        if target == c {
            return Err("la Catin ne peut pas trinquer avec elle-même".into());
        }
        if self.is(target, Role::God) {
            return Err("le rôle de Catin ne peut pas passer à Dieu".into());
        }
        self.roles.insert(Role::Courtesan, target);
        self.players[target].stats.roles_obtenus += 1;
        io.info(&format!(
            "{} a trinqué avec {} : {} devient Catin.",
            self.name(c),
            self.name(target),
            self.name(target)
        ));
        Ok(())
    }

    // ---------------------------------------------------------------- tour

    /// Joue le tour du joueur courant, puis passe au suivant.
    pub fn play_turn(&mut self, io: &mut dyn Io) {
        let p = self.current;
        self.turn += 1;
        io.info(&format!("── Tour {} : {} ──", self.turn, self.name(p)));

        self.start_of_turn(p, io);

        let roll = io.roll3(&self.name(p));
        self.players[p].stats.jets += 1;
        io.info(&format!("{} fait {roll}", self.name(p)));
        let roll = self.seer_adjust(roll, io);
        self.stake = u32::from(roll.stake());

        self.prisoner_threes(&roll, io);
        let pair = roll.pair();
        if self.is(p, Role::Prisoner) && (pair.0 == 3 || pair.1 == 3) {
            io.info(&format!("{} sort de prison (3-X) et boit ★.", self.name(p)));
            self.roles.remove(&Role::Prisoner);
            self.drink(p, self.stake, io);
        }

        if self.same_pair_duel && !roll.is_triple()
            && let Some((q, last)) = self.last_pair
                && q != p && last == pair {
                    io.info(&format!(
                        "Même jet {}-{} que {} : duel !",
                        pair.0,
                        pair.1,
                        self.name(q)
                    ));
                    self.duel(q, p, Penalty::Difference { factor: 1 }, false, io);
                }
        self.last_pair = Some((p, pair));

        let mut did_something = false;
        for effect in resolve(&roll) {
            did_something |= self.apply(p, effect, io);
        }
        if !did_something {
            io.info(&format!("Le jet ne fait rien : {} boit 1.", self.name(p)));
            self.drink(p, 1, io);
        }

        self.current = (p + 1) % self.players.len();
    }

    /// Début de tour : un rôle spécial se change en son rôle associé.
    fn start_of_turn(&mut self, p: PlayerId, io: &mut dyn Io) {
        let mine: Vec<SpecialRole> = SpecialRole::ALL
            .into_iter()
            .filter(|s| self.special_holder(*s) == Some(p))
            .collect();
        for s in mine {
            self.specials.remove(&s);
            let role = s.becomes();
            let allowed = match s {
                SpecialRole::Tramp | SpecialRole::Harlot => !self.is(p, Role::God),
                SpecialRole::Apprentice => {
                    !self.is(p, Role::God)
                        && !self.is(p, Role::Hero)
                        && self.holder(Role::Hero).is_some()
                }
                _ => true,
            };
            if !allowed {
                io.info(&format!("{} n'est plus {s} et ne peut pas devenir {role}.", self.name(p)));
                continue;
            }
            if self.is(p, role) {
                io.info(&format!("{} n'est plus {s} et reste {role}.", self.name(p)));
                continue;
            }
            match self.holder(role) {
                Some(q) => io.info(&format!(
                    "{} n'est plus {s} et prend le rôle {role} à {} (sans duel).",
                    self.name(p),
                    self.name(q)
                )),
                None => io.info(&format!("{} n'est plus {s}.", self.name(p))),
            }
            self.assign(p, role, io);
        }
    }

    /// Devin : peut modifier un dé de ±1, une fois par jet.
    fn seer_adjust(&mut self, roll: Roll, io: &mut dyn Io) -> Roll {
        let Some(s) = self.special_holder(SpecialRole::Seer) else {
            return roll;
        };
        let values = [roll.a.value(), roll.b.value(), roll.star.value()];
        let labels = ["dé 1", "dé 2", "dé ★"];
        let mut options = Vec::new();
        let mut moves = Vec::new();
        for (i, v) in values.iter().enumerate() {
            for delta in [1i8, -1] {
                let nv = *v as i8 + delta;
                if (1..=6).contains(&nv) {
                    options.push(format!("{} : {v} → {nv}", labels[i]));
                    moves.push((i, nv as u8));
                }
            }
        }
        let prompt = format!("{} (Devin), modifier un dé de ±1 ?", self.name(s));
        let Some(k) = io.choose(&prompt, &options, true) else {
            return roll;
        };
        let (i, nv) = moves[k];
        let mut values = values;
        values[i] = nv;
        let new = Roll::new(values[0], values[1], values[2]).expect("valeur 1 à 6");
        io.info(&format!("Le Devin modifie le jet : {new}"));
        new
    }

    /// Le Prisonnier boit 1 par 3 visible sur les dés.
    fn prisoner_threes(&mut self, roll: &Roll, io: &mut dyn Io) {
        let Some(pr) = self.holder(Role::Prisoner) else {
            return;
        };
        let threes = [roll.a, roll.b, roll.star].iter().filter(|f| f.value() == 3).count() as u32;
        if threes > 0 {
            io.info(&format!("{threes} × 3 sur les dés : le Prisonnier {} boit.", self.name(pr)));
            self.drink(pr, threes, io);
        }
    }

    /// Applique un effet. Renvoie `false` s'il n'a rien fait.
    fn apply(&mut self, p: PlayerId, effect: Effect, io: &mut dyn Io) -> bool {
        match effect {
            Effect::TakeRole { role, contestable } => self.take_role(p, role, contestable, io),
            Effect::TakeSpecialRole(s) => self.take_special(p, s, io),
            Effect::Distribute(n) => {
                self.distribute(p, u32::from(n), io);
                true
            }
            Effect::VillageAttack { stake } => {
                self.village_attack(u32::from(stake), io);
                true
            }
            Effect::VillageParty { stake } => {
                io.info(&format!("Fête de village : tout le monde boit {stake} !"));
                for q in 0..self.players.len() {
                    self.drink(q, u32::from(stake), io);
                }
                true
            }
            Effect::NothingDrinkOne => false,
        }
    }

    // ---------------------------------------------------------------- rôles

    fn take_role(&mut self, p: PlayerId, role: Role, contestable: bool, io: &mut dyn Io) -> bool {
        let refusal = match role {
            Role::Hero if self.is(p, Role::God) => Some("il est Dieu"),
            Role::Squire if self.is(p, Role::God) => Some("il est Dieu"),
            Role::Squire if self.is(p, Role::Hero) => Some("il est Héros"),
            Role::Squire if self.holder(Role::Hero).is_none() => Some("il n'y a pas de Héros"),
            Role::Prisoner if self.holder(Role::Prisoner).is_some_and(|q| q != p) => {
                Some("il y a déjà un Prisonnier")
            }
            Role::Princess if self.holder(Role::Hero).is_none() => Some("il n'y a pas de Héros"),
            _ => None,
        };
        if let Some(reason) = refusal {
            io.info(&format!("{} ne peut pas devenir {role} ({reason}) : boit ★.", self.name(p)));
            self.drink(p, self.stake, io);
            return true;
        }

        match self.holder(role) {
            Some(q) if q == p => {
                io.info(&format!("{} est déjà {role} : le jet ne fait rien, boit ★.", self.name(p)));
                self.drink(p, self.stake, io);
                true
            }
            Some(q) if !contestable => {
                io.info(&format!("{} prend le rôle {role} à {} sans duel.", self.name(p), self.name(q)));
                self.assign(p, role, io);
                true
            }
            Some(q) => {
                io.info(&format!("{} est déjà {role} : duel !", self.name(q)));
                let (penalty, sec) = match role {
                    Role::God => (Penalty::Difference { factor: self.stake }, false),
                    Role::Innkeeper => (Penalty::Difference { factor: 1 }, true),
                    _ => (Penalty::Difference { factor: 1 }, false),
                };
                let winner = self.duel(p, q, penalty, sec, io);
                if winner == p {
                    self.assign(p, role, io);
                } else {
                    io.info(&format!("{} reste {role}.", self.name(q)));
                }
                true
            }
            None => {
                self.assign(p, role, io);
                true
            }
        }
    }

    /// Donne un rôle (en le retirant à son titulaire éventuel) et applique ses conséquences.
    fn assign(&mut self, p: PlayerId, role: Role, io: &mut dyn Io) {
        self.roles.insert(role, p);
        self.players[p].stats.roles_obtenus += 1;
        io.info(&format!("{} devient {role}.", self.name(p)));
        match role {
            Role::God => {
                for r in [Role::Hero, Role::Courtesan, Role::Squire] {
                    if self.is(p, r) {
                        self.lose_role(p, r, io);
                    }
                }
            }
            Role::Prisoner => {
                if self.is(p, Role::Hero) {
                    self.lose_role(p, Role::Hero, io);
                }
                io.info(&format!("{} entre en prison et boit ★.", self.name(p)));
                self.drink(p, self.stake, io);
            }
            Role::Hero
                if self.is(p, Role::Squire) => {
                    self.roles.remove(&Role::Squire);
                }
            _ => {}
        }
    }

    /// Un joueur perd un rôle sans que personne ne le reprenne.
    fn lose_role(&mut self, p: PlayerId, role: Role, io: &mut dyn Io) {
        self.roles.remove(&role);
        io.info(&format!("{} perd le rôle {role}.", self.name(p)));
        if role == Role::Hero {
            if let Some(s) = self.holder(Role::Squire) {
                self.roles.remove(&Role::Squire);
                self.roles.insert(Role::Hero, s);
                self.players[s].stats.roles_obtenus += 1;
                io.info(&format!("L'Écuyer {} devient Héros.", self.name(s)));
            } else if let Some(pr) = self.holder(Role::Princess) {
                io.info(&format!(
                    "La Princesse {} ne peut plus donner jusqu'au prochain Héros.",
                    self.name(pr)
                ));
            }
        }
    }

    fn take_special(&mut self, p: PlayerId, s: SpecialRole, io: &mut dyn Io) -> bool {
        if let Some(q) = self.special_holder(s) {
            if q != p {
                io.info(&format!("{} est déjà {s} : {} boit ★.", self.name(q), self.name(p)));
                self.drink(p, self.stake, io);
                return true;
            }
            return false;
        }
        self.specials.insert(s, p);
        self.players[p].stats.roles_obtenus += 1;
        io.info(&format!(
            "Brelan ! {} devient {s} jusqu'à son prochain tour (puis {}).",
            self.name(p),
            s.becomes()
        ));
        match s {
            SpecialRole::Tramp => self.drink(p, self.stake, io),
            SpecialRole::Demon => self.distribute(p, self.stake, io),
            _ => {}
        }
        true
    }

    // ---------------------------------------------------------------- dés à 1

    /// Jet à 1 dé. Si le lanceur est le Héros, l'Oracle peut prédire le dé.
    fn roll_one(&mut self, p: PlayerId, io: &mut dyn Io) -> u8 {
        let oracle = self
            .holder(Role::Oracle)
            .filter(|&o| o != p && self.is(p, Role::Hero));
        let prediction = oracle.and_then(|o| {
            let prompt = format!(
                "{} (Oracle), prédire le dé du Héros {} ? (1 à 6)",
                self.name(o),
                self.name(p)
            );
            io.number(&prompt, 1, 6, true)
        });
        let v = self.raw_roll_one(p, io);
        if let (Some(o), Some(pred)) = (oracle, prediction) {
            if v == pred {
                io.info(&format!("Prédiction juste ! L'Oracle {} distribue ★.", self.name(o)));
                self.distribute(o, self.stake, io);
            } else {
                io.info(&format!("Prédiction ratée : l'Oracle {} boit la différence.", self.name(o)));
                self.drink(o, u32::from(v.abs_diff(pred)), io);
            }
        }
        v
    }

    fn raw_roll_one(&mut self, p: PlayerId, io: &mut dyn Io) -> u8 {
        let v = io.roll1(&self.name(p));
        io.info(&format!("{} fait {v}", self.name(p)));
        v
    }

    /// Duel à 1 dé chacun : le plus bas perd. Égalité : manche suivante ×2, ×3…
    fn duel(&mut self, a: PlayerId, b: PlayerId, penalty: Penalty, sec: bool, io: &mut dyn Io) -> PlayerId {
        let mut round = 1u32;
        loop {
            let mult = if round > 1 { format!(" (×{round})") } else { String::new() };
            io.info(&format!("Duel {} contre {}, manche {round}{mult}", self.name(a), self.name(b)));
            let ra = self.roll_one(a, io);
            let rb = self.roll_one(b, io);
            if ra == rb {
                io.info("Égalité, on rejoue !");
                round += 1;
                continue;
            }
            let (w, l) = if ra > rb { (a, b) } else { (b, a) };
            let amount = match penalty {
                Penalty::Difference { factor } => u32::from(ra.abs_diff(rb)) * factor * round,
                Penalty::Fixed(n) => n * round,
            };
            self.players[w].stats.duels_gagnes += 1;
            self.players[l].stats.duels_perdus += 1;
            io.info(&format!("{} gagne le duel.", self.name(w)));
            if sec {
                self.drink_sec(l, amount, io);
            } else {
                self.drink(l, amount, io);
            }
            return w;
        }
    }

    // ---------------------------------------------------------------- village

    fn village_attack(&mut self, stake: u32, io: &mut dyn Io) {
        io.info(&format!("Dieu attaque le village ! ({stake} gorgée(s) en jeu)"));
        let Some(god) = self.holder(Role::God) else {
            io.info("Pas de Dieu : duel entre les deux premiers joueurs qui prennent le défi.");
            let names = self.names();
            let a = io.choose("Premier joueur ?", &names, false).unwrap_or(0);
            let others: Vec<usize> = (0..names.len()).filter(|&i| i != a).collect();
            let other_names: Vec<String> = others.iter().map(|&i| names[i].clone()).collect();
            let b = others[io.choose("Second joueur ?", &other_names, false).unwrap_or(0)];
            self.duel(a, b, Penalty::Fixed(stake), false, io);
            return;
        };

        // 1. Catin
        if let Some(c) = self.holder(Role::Courtesan).filter(|&c| c != god) {
            io.info(&format!("La Catin {} s'interpose.", self.name(c)));
            let v = self.raw_roll_one(c, io);
            if v == 1 {
                io.info("Dieu perd et boit les gorgées en jeu !");
                self.drink(god, stake, io);
                return;
            }
            self.drink(c, u32::from(v), io);
        }

        // 2. Oracle, 3. Héros
        let Some(hero) = self.holder(Role::Hero).filter(|&h| h != god) else {
            io.info("Aucun Héros pour défendre le village : Dieu gagne et distribue.");
            self.distribute(god, stake, io);
            return;
        };
        let oracle = self.holder(Role::Oracle).filter(|&o| o != god && o != hero);
        let prediction = oracle.and_then(|o| {
            let prompt = format!("{} (Oracle), prédire le dé du Héros (1 à 6) ?", self.name(o));
            io.number(&prompt, 1, 6, true)
        });
        let raw = self.raw_roll_one(hero, io);
        let v = match prediction {
            Some(pred) if raw < pred => raw + 1,
            Some(pred) if raw > pred => raw - 1,
            _ => raw,
        };
        if v != raw {
            io.info(&format!("L'Oracle dévie le dé : {raw} → {v}"));
        }
        if let (Some(o), Some(pred)) = (oracle, prediction)
            && v == pred {
                io.info(&format!("Prédiction juste ! L'Oracle {} distribue {pred}.", self.name(o)));
                self.distribute(o, u32::from(pred), io);
            }
        match v {
            1 => {
                io.info(&format!("Le Héros {} est foudroyé !", self.name(hero)));
                self.lose_role(hero, Role::Hero, io);
                self.cul_sec(hero, io);
                self.distribute(god, stake, io);
            }
            2 | 3 => {
                io.info("Le Héros est blessé : il boit et Dieu distribue.");
                self.drink(hero, stake, io);
                self.distribute(god, stake, io);
            }
            4 | 5 => {
                io.info("Dieu gagne et distribue.");
                self.distribute(god, stake, io);
            }
            _ => {
                io.info("Le Héros gagne : Dieu boit les gorgées en jeu !");
                self.drink(god, stake, io);
            }
        }
    }

    // ---------------------------------------------------------------- gorgées

    /// Distribution de `n` gorgées : Gourgandine, répartition, Aubergiste.
    fn distribute(&mut self, from: PlayerId, n: u32, io: &mut dyn Io) {
        if n == 0 {
            return;
        }
        io.info(&format!("{} distribue {n}.", self.name(from)));
        if let Some(h) = self.special_holder(SpecialRole::Harlot).filter(|&h| h != from) {
            io.info(&format!("La Gourgandine {} s'interpose !", self.name(h)));
            let v = self.roll_one(h, io);
            if v == 1 {
                io.info(&format!("{} boit le double et ne distribue pas.", self.name(from)));
                self.drink(from, 2 * n, io);
                return;
            }
            self.drink(h, u32::from(v), io);
        }

        let names = self.names();
        let prompt = format!("{}, répartissez {n} gorgée(s)", self.name(from));
        let mut alloc = io.allocate(&prompt, n, &names);

        if let Some(k) = self.holder(Role::Innkeeper) {
            let prompt = format!("{} (Aubergiste), modifier la distribution de ±1 par joueur ?", self.name(k));
            if io.confirm(&prompt) {
                let opts = vec!["+1".to_string(), "-1".to_string()];
                for (t, q) in alloc.iter_mut() {
                    let prompt = format!("{} reçoit {q}", names[*t]);
                    match io.choose(&prompt, &opts, true) {
                        Some(0) => *q += 1,
                        Some(_) => *q = q.saturating_sub(1),
                        None => {}
                    }
                }
            }
        }

        for (t, q) in alloc {
            if q > 0 {
                self.players[from].stats.gorgees_distribuees += q;
                self.drink(t, q, io);
            }
        }
    }

    /// Un joueur doit boire `n` gorgées : Dragon, Princesse et Impératrice peuvent réagir.
    fn drink(&mut self, p: PlayerId, n: u32, io: &mut dyn Io) {
        if n == 0 {
            return;
        }
        if n >= 2 {
            if self.is(p, Role::Dragon) {
                let opts = vec![
                    format!("vers {} (suivant)", self.name(self.neighbor(p, true))),
                    format!("vers {} (précédent)", self.name(self.neighbor(p, false))),
                ];
                let prompt = format!("{} (Dragon) doit boire {n} : souffler ?", self.name(p));
                if let Some(dir) = io.choose(&prompt, &opts, true) {
                    self.breath(p, n, dir == 0, io);
                    return;
                }
            }
            if self.is(p, Role::Princess)
                && let Some(h) = self.holder(Role::Hero).filter(|&h| h != p) {
                    let half = n / 2;
                    let prompt = format!(
                        "{} (Princesse) doit boire {n} : donner {half} au Héros {} ?",
                        self.name(p),
                        self.name(h)
                    );
                    if io.confirm(&prompt) {
                        self.record(h, half, io);
                        self.record(p, n - half, io);
                        return;
                    }
                }
            if self.special_holder(SpecialRole::Empress) == Some(p) {
                let half = n / 2;
                let others: Vec<usize> = (0..self.players.len()).filter(|&i| i != p).collect();
                let names: Vec<String> = others.iter().map(|&i| self.name(i)).collect();
                let prompt = format!("{} (Impératrice) doit boire {n} : donner {half} à…", self.name(p));
                if let Some(k) = io.choose(&prompt, &names, true) {
                    self.record(others[k], half, io);
                    self.record(p, n - half, io);
                    return;
                }
            }
        }
        self.record(p, n, io);
    }

    fn neighbor(&self, p: PlayerId, next: bool) -> PlayerId {
        let n = self.players.len();
        if next { (p + 1) % n } else { (p + n - 1) % n }
    }

    /// Souffle du Dragon : voisin (n−1), suivant (n−2)… jusqu'à 0, Dragon compris.
    fn breath(&mut self, p: PlayerId, n: u32, next: bool, io: &mut dyn Io) {
        io.info(&format!("{} souffle ses {n} gorgées !", self.name(p)));
        let mut target = p;
        for k in 1..n {
            target = self.neighbor(target, next);
            self.record(target, n - k, io);
        }
    }

    /// Comptabilise une gorgée bue, puis la réaction en chaîne de l'Écuyer et de l'Apprenti.
    fn record(&mut self, p: PlayerId, n: u32, io: &mut dyn Io) {
        if n == 0 {
            return;
        }
        let mut squire_done = false;
        self.record_chain(p, n, None, &mut squire_done, io);
    }

    /// `why` : pourquoi ce joueur boit (suivi du Héros, copie de l'Apprenti), `None` pour une gorgée directe.
    /// L'Écuyer suit le Héros une seule fois par chaîne : sinon un Apprenti qui est aussi Héros
    /// boirait sans fin (Héros → Écuyer → Apprenti-Héros → Écuyer…).
    fn record_chain(
        &mut self,
        p: PlayerId,
        n: u32,
        why: Option<&str>,
        squire_done: &mut bool,
        io: &mut dyn Io,
    ) {
        self.players[p].stats.gorgees_bues += n;
        match why {
            Some(why) => io.info(&format!("  → {} boit {n} {why}", self.name(p))),
            None => io.info(&format!("  → {} boit {n}", self.name(p))),
        }
        if !*squire_done
            && self.is(p, Role::Hero)
            && let Some(s) = self.holder(Role::Squire).filter(|&s| s != p)
        {
            *squire_done = true;
            self.record_chain(s, n, Some("(Écuyer, avec le Héros)"), squire_done, io);
        }
        if let Some(a) = self.special_holder(SpecialRole::Apprentice).filter(|&a| a != p) {
            let why = format!("(Apprenti, copie {})", self.name(p));
            self.record_chain(a, n, Some(&why), squire_done, io);
        }
    }

    fn drink_sec(&mut self, p: PlayerId, n: u32, io: &mut dyn Io) {
        if n == 0 {
            return;
        }
        self.players[p].stats.gorgees_en_sec += n;
        io.info(&format!("  → {} boit {n} en sec", self.name(p)));
    }

    fn cul_sec(&mut self, p: PlayerId, io: &mut dyn Io) {
        self.players[p].stats.culs_secs += 1;
        io.info(&format!("  → {} boit cul sec !", self.name(p)));
    }
}

/// Nom exact (casse ignorée), sinon début de nom unique.
pub fn find_by_name(names: &[String], query: &str) -> Option<usize> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return None;
    }
    if let Some(i) = names.iter().position(|n| n.to_lowercase() == q) {
        return Some(i);
    }
    let matches: Vec<usize> = names
        .iter()
        .enumerate()
        .filter(|(_, n)| n.to_lowercase().starts_with(&q))
        .map(|(i, _)| i)
        .collect();
    (matches.len() == 1).then(|| matches[0])
}

#[cfg(test)]
mod tests;
