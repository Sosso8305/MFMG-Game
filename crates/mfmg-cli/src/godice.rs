//! Vrais GoDice via la crate `kybos` (transport btleplug).
//!
//! Le moteur est synchrone : chaque jet attend les événements Bluetooth dans un
//! runtime tokio dédié (`block_on`).

use std::collections::{HashMap, HashSet};
use std::pin::Pin;
use std::time::Duration;

use futures::{FutureExt, Stream, StreamExt};
use kybos::btleplug::{Die, DieEvent, DieId, Notification, PulseOptions, Rgb, Shell, StableKind, default_adapter, merge, scan};
use mfmg_core::{Dice, Roll};
use tokio::runtime::Runtime;

/// Couleur de la LED du dé ★.
const STAR_COLOR: Rgb = Rgb::new(255, 140, 0);
/// Clignotement du dé ★ : 0,4 s allumé, 0,4 s éteint. Un pulse GoDice a un nombre fini de
/// clignotements (255 au plus, soit environ 3 min 20) : il est relancé à chaque jet complet.
const STAR_PULSE: PulseOptions = PulseOptions::new(255, 40, 40, STAR_COLOR);
/// Clignotement des 3 dés au lancement du jeu : 5 éclats blancs de 0,3 s.
const STARTUP_PULSE: PulseOptions = PulseOptions::new(5, 30, 30, Rgb::WHITE);
/// Durée du clignotement de lancement (5 × 0,6 s), avant que le dé ★ prenne le relais.
const STARTUP_PULSE_DURATION: Duration = Duration::from_millis(5 * 600);
const SCAN_TIMEOUT: Duration = Duration::from_secs(30);

pub struct GoDice {
    rt: Runtime,
    dice: Vec<Die>,
    star: DieId,
    events: Pin<Box<dyn Stream<Item = Notification> + Send>>,
}

type BoxError = Box<dyn std::error::Error>;

impl GoDice {
    /// Cherche et connecte 3 GoDice, fait clignoter les 3 dés, puis le dé ★ seul.
    pub fn connect() -> Result<Self, BoxError> {
        let rt = Runtime::new()?;
        let dice = rt.block_on(async {
            let adapter = default_adapter().await?;
            println!("Recherche de 3 GoDice (secouez-les pour les réveiller)…");
            let found = scan(&adapter, 3, SCAN_TIMEOUT).await?;
            if found.len() < 3 {
                return Err::<_, BoxError>(
                    format!("{} dé(s) trouvé(s) sur 3. Rapprochez-les et réessayez.", found.len()).into(),
                );
            }
            let mut dice = Vec::new();
            for f in found.iter().take(3) {
                let die = Die::connect(f, Shell::D6).await?;
                let battery = die.battery_level().await?;
                println!("  {} connecté, batterie {battery} %", die.id());
                dice.push(die);
            }
            println!("Les 3 dés clignotent : ils sont prêts.");
            for die in &dice {
                die.pulse(STARTUP_PULSE).await?;
            }
            tokio::time::sleep(STARTUP_PULSE_DURATION).await;
            // Le dernier dé (ordre stable par nom) devient le dé ★.
            for die in &dice {
                die.leds_off().await?;
            }
            dice[2].pulse(STAR_PULSE).await?;
            Ok(dice)
        })?;
        let star = dice[2].id().clone();
        println!("Le dé ★ est {star} : il clignote en orange.");
        let events = {
            let _guard = rt.enter();
            Box::pin(merge(&dice)) as Pin<Box<dyn Stream<Item = Notification> + Send>>
        };
        // Ctrl+C : le destructeur ne tourne pas, on enregistre donc le même nettoyage à part.
        let handle = rt.handle().clone();
        let to_close = dice.clone();
        crate::shutdown::on_exit(move || {
            println!("Extinction et déconnexion des dés…");
            handle.block_on(close_all(&to_close));
        });
        Ok(GoDice { rt, dice, star, events })
    }

    /// Lance ou arrête le clignotement du dé ★. Une erreur LED n'interrompt pas la partie.
    fn star_pulse(&mut self, on: bool) {
        let Some(die) = self.dice.iter().find(|d| *d.id() == self.star).cloned() else {
            return;
        };
        let result = self.rt.block_on(async {
            if on { die.pulse(STAR_PULSE).await } else { die.stop_pulse().await }
        });
        if let Err(e) = result {
            println!("(LED du dé ★ : {e})");
        }
    }

    /// Oublie les événements reçus avant l'invite (dés bousculés, etc.).
    fn drain(&mut self) {
        let _guard = self.rt.enter();
        while let Some(Some(_)) = self.events.next().now_or_never() {}
    }

    fn next_event(&mut self) -> Notification {
        self.rt
            .block_on(self.events.next())
            .expect("plus aucun dé connecté")
    }
}

impl Dice for GoDice {
    fn roll3(&mut self, player: &str) -> Roll {
        println!("[dés] {player}, lancez les 3 dés (★ = celui qui clignote en orange)…");
        self.star_pulse(true);
        self.drain();
        let mut faces: HashMap<DieId, u8> = HashMap::new();
        let mut rolling: HashSet<DieId> = HashSet::new();
        loop {
            let n = self.next_event();
            match n.event {
                DieEvent::Rolling => {
                    rolling.insert(n.die.clone());
                    faces.remove(&n.die);
                }
                DieEvent::Settled { face, kind: StableKind::Stable, .. } => {
                    rolling.remove(&n.die);
                    faces.insert(n.die, face.clamp(1, 6));
                }
                DieEvent::Settled { kind: StableKind::Tilt, .. } => {
                    rolling.remove(&n.die);
                    faces.remove(&n.die);
                    println!("Un dé est penché : relancez-le.");
                }
                DieEvent::Disconnected => println!("Attention : {} s'est déconnecté.", n.die),
                _ => {}
            }
            if faces.len() == 3 && rolling.is_empty() {
                break;
            }
        }
        let star = faces[&self.star];
        let classic: Vec<u8> = self
            .dice
            .iter()
            .filter(|d| *d.id() != self.star)
            .map(|d| faces[d.id()])
            .collect();
        self.star_pulse(false);
        Roll::new(classic[0], classic[1], star).expect("faces de 1 à 6")
    }

    fn roll1(&mut self, player: &str) -> u8 {
        println!("[dé] {player}, lancez 1 dé (n'importe lequel)…");
        self.drain();
        loop {
            let n = self.next_event();
            match n.event {
                DieEvent::Settled { face, kind: StableKind::Stable, .. } => return face.clamp(1, 6),
                DieEvent::Settled { kind: StableKind::Tilt, .. } => println!("Dé penché : relancez-le."),
                DieEvent::Disconnected => println!("Attention : {} s'est déconnecté.", n.die),
                _ => {}
            }
        }
    }
}

impl Drop for GoDice {
    fn drop(&mut self) {
        let dice = std::mem::take(&mut self.dice);
        self.rt.block_on(close_all(&dice));
    }
}

/// Arrête le clignotement, éteint les LED et déconnecte chaque dé.
/// Un dé qui ne répond pas est abandonné au bout de 2 s pour ne pas bloquer la sortie.
async fn close_all(dice: &[Die]) {
    for die in dice {
        let close = async {
            let _ = die.stop_pulse().await;
            let _ = die.leds_off().await;
            let _ = die.disconnect().await;
        };
        if tokio::time::timeout(Duration::from_secs(2), close).await.is_err() {
            println!("({} ne répond pas, abandonné)", die.id());
        }
    }
}
