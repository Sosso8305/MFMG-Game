//! « Mon foie est mon glaive » en ligne de commande.

#[cfg(feature = "godice")]
mod godice;
mod shutdown;
mod sim;
mod term;

use std::time::{SystemTime, UNIX_EPOCH};

use clap::Parser;
use mfmg_core::{Dice, Game, Roll, Ui};

use crate::term::{Term, ask, read_line};

/// MFMG — Mon foie est mon glaive, version terminal.
#[derive(Parser)]
#[command(version)]
struct Args {
    /// Joueurs dans l'ordre de jeu (sens horaire), séparés par des virgules.
    #[arg(short, long, value_delimiter = ',')]
    joueurs: Vec<String>,

    /// Simulation : jets saisis au clavier ou tirés au hasard, sans GoDice.
    #[arg(long)]
    sim: bool,

    /// Désactive le duel quand deux joueurs consécutifs font le même jet.
    #[arg(long)]
    sans_duel_meme_jet: bool,
}

/// Les dés et le terminal réunis : ce que le moteur appelle pendant un tour.
struct Table {
    dice: Box<dyn Dice>,
    term: Term,
}

impl Dice for Table {
    fn roll3(&mut self, player: &str) -> Roll {
        self.dice.roll3(player)
    }
    fn roll1(&mut self, player: &str) -> u8 {
        self.dice.roll1(player)
    }
}

impl Ui for Table {
    fn info(&mut self, msg: &str) {
        self.term.info(msg)
    }
    fn choose(&mut self, prompt: &str, options: &[String], optional: bool) -> Option<usize> {
        self.term.choose(prompt, options, optional)
    }
    fn number(&mut self, prompt: &str, min: u8, max: u8, optional: bool) -> Option<u8> {
        self.term.number(prompt, min, max, optional)
    }
    fn confirm(&mut self, prompt: &str) -> bool {
        self.term.confirm(prompt)
    }
    fn allocate(&mut self, prompt: &str, total: u32, players: &[String]) -> Vec<(usize, u32)> {
        self.term.allocate(prompt, total, players)
    }
}

const HELP: &str = "\
Commandes (entre deux jets) :
  Entrée              lancer les dés pour le joueur dont c'est le tour
  roles  (r)          qui détient quel rôle
  stats  (s)          gorgées et statistiques
  trinque <joueur>    la Catin a trinqué avec <joueur> : il devient Catin
  paires on|off       active / désactive le duel « même jet consécutif »
  aide   (?)          cette aide
  fin                 termine la partie, affiche et enregistre les stats";

fn main() {
    let args = Args::parse();
    shutdown::install_ctrl_c();
    println!("=== MFMG — Mon foie est mon glaive ===\n");

    let mut game = loop {
        let names = if args.joueurs.is_empty() {
            ask("Joueurs dans l'ordre de jeu, séparés par des virgules : ")
                .split(',')
                .map(str::to_string)
                .collect()
        } else {
            args.joueurs.clone()
        };
        match Game::new(names) {
            Ok(g) => break g,
            Err(e) if args.joueurs.is_empty() => println!("Erreur : {e}"),
            Err(e) => {
                eprintln!("Erreur : {e}");
                std::process::exit(2);
            }
        }
    };
    game.same_pair_duel = !args.sans_duel_meme_jet;

    let dice = match open_dice(args.sim) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("Erreur : {e}");
            eprintln!("Astuce : `mfmg --sim` pour jouer sans GoDice.");
            std::process::exit(1);
        }
    };
    let mut table = Table { dice, term: Term };

    println!("\n{HELP}\n");
    loop {
        let name = game.players()[game.current()].name.clone();
        let Some(line) = read_line(&format!("\n> Au tour de {name} (Entrée = lancer, ? = aide) : ")) else {
            break;
        };
        let mut words = line.split_whitespace();
        let cmd = words.next().unwrap_or("").to_lowercase();
        let rest: Vec<&str> = words.collect();
        match cmd.as_str() {
            "" => game.play_turn(&mut table),
            "r" | "roles" | "rôles" => print_roles(&game),
            "s" | "stats" => print_stats(&game),
            "?" | "aide" | "help" => println!("{HELP}"),
            "fin" | "quit" | "q" => break,
            "trinque" => match game.find_player(&rest.join(" ")) {
                Some(t) => {
                    if let Err(e) = game.toast(t, &mut table) {
                        println!("Impossible : {e}.");
                    }
                }
                None => println!("Joueur inconnu. Usage : trinque <joueur>"),
            },
            "paires" => match rest.first().copied() {
                Some("on") => game.same_pair_duel = true,
                Some("off") => game.same_pair_duel = false,
                _ => println!(
                    "Duel « même jet consécutif » : {}. Usage : paires on|off",
                    if game.same_pair_duel { "activé" } else { "désactivé" }
                ),
            },
            _ => println!("Commande inconnue. Tapez ? pour l'aide."),
        }
    }

    println!("\n=== Fin de partie ===");
    print_stats(&game);
    save_stats(&game);
}

#[cfg(feature = "godice")]
fn open_dice(sim: bool) -> Result<Box<dyn Dice>, Box<dyn std::error::Error>> {
    if sim {
        Ok(Box::new(sim::SimDice::new()))
    } else {
        Ok(Box::new(godice::GoDice::connect()?))
    }
}

#[cfg(not(feature = "godice"))]
fn open_dice(sim: bool) -> Result<Box<dyn Dice>, Box<dyn std::error::Error>> {
    if !sim {
        println!("Compilé sans GoDice : mode simulation.");
    }
    Ok(Box::new(sim::SimDice::new()))
}

fn print_roles(game: &Game) {
    for (i, p) in game.players().iter().enumerate() {
        let roles = game.roles_of(i);
        let roles = if roles.is_empty() { "—".to_string() } else { roles.join(", ") };
        println!("  {:<14} {roles}", p.name);
    }
}

fn print_stats(game: &Game) {
    println!(
        "  {:<14} {:>6} {:>6} {:>8} {:>6} {:>6} {:>8} {:>5}",
        "Joueur", "bues", "données", "cul sec", "en sec", "rôles", "duels", "jets"
    );
    for p in game.players() {
        let s = &p.stats;
        println!(
            "  {:<14} {:>6} {:>6} {:>8} {:>6} {:>6} {:>8} {:>5}",
            p.name,
            s.gorgees_bues,
            s.gorgees_distribuees,
            s.culs_secs,
            s.gorgees_en_sec,
            s.roles_obtenus,
            format!("{}/{}", s.duels_gagnes, s.duels_gagnes + s.duels_perdus),
            s.jets
        );
    }
}

fn save_stats(game: &Game) {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let path = format!("mfmg-stats-{secs}.json");
    let report = serde_json::json!({
        "tours": game.turn(),
        "joueurs": game.players(),
    });
    match std::fs::write(&path, serde_json::to_string_pretty(&report).unwrap()) {
        Ok(()) => println!("Statistiques enregistrées dans {path}"),
        Err(e) => println!("Impossible d'enregistrer les statistiques : {e}"),
    }
}
