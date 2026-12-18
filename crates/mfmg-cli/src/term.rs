//! Interface joueurs dans le terminal.

use std::io::{BufRead, Write};

use mfmg_core::Ui;
use mfmg_core::game::find_by_name;

/// Lit une ligne sur l'entrée standard. En fin d'entrée (Ctrl+Z / Ctrl+D), renvoie `None`.
pub fn read_line(prompt: &str) -> Option<String> {
    print!("{prompt}");
    std::io::stdout().flush().ok();
    let mut line = String::new();
    match std::io::stdin().lock().read_line(&mut line) {
        Ok(0) | Err(_) => None,
        Ok(_) => Some(line.trim().to_string()),
    }
}

/// Comme [`read_line`], mais quitte le programme en fin d'entrée.
pub fn ask(prompt: &str) -> String {
    read_line(prompt).unwrap_or_else(|| {
        println!("\nEntrée fermée, fin du programme.");
        crate::shutdown::exit(0)
    })
}

pub struct Term;

impl Ui for Term {
    fn info(&mut self, msg: &str) {
        println!("{msg}");
    }

    fn choose(&mut self, prompt: &str, options: &[String], optional: bool) -> Option<usize> {
        println!("{prompt}");
        for (i, o) in options.iter().enumerate() {
            println!("  {}) {o}", i + 1);
        }
        let hint = if optional { "Numéro ou nom (Entrée = non) : " } else { "Numéro ou nom : " };
        loop {
            let line = ask(hint);
            if line.is_empty() && optional {
                return None;
            }
            if let Ok(n) = line.parse::<usize>() {
                if (1..=options.len()).contains(&n) {
                    return Some(n - 1);
                }
            } else if let Some(i) = find_by_name(options, &line) {
                return Some(i);
            }
            println!("Réponse invalide.");
        }
    }

    fn number(&mut self, prompt: &str, min: u8, max: u8, optional: bool) -> Option<u8> {
        let hint = if optional { " (Entrée = non) : " } else { " : " };
        loop {
            let line = ask(&format!("{prompt}{hint}"));
            if line.is_empty() && optional {
                return None;
            }
            match line.parse::<u8>() {
                Ok(n) if (min..=max).contains(&n) => return Some(n),
                _ => println!("Entrez un nombre de {min} à {max}."),
            }
        }
    }

    fn confirm(&mut self, prompt: &str) -> bool {
        let line = ask(&format!("{prompt} (o/N) : "));
        matches!(line.to_lowercase().as_str(), "o" | "oui" | "y" | "yes")
    }

    fn allocate(&mut self, prompt: &str, total: u32, players: &[String]) -> Vec<(usize, u32)> {
        println!("{prompt}");
        println!("  Joueurs : {}", players.join(", "));
        println!("  Format : « Bob 2 Chloé 1 », ou un seul nom pour tout lui donner.");
        loop {
            let line = ask("  Répartition : ");
            match parse_allocation(&line, total, players) {
                Ok(alloc) => return alloc,
                Err(e) => println!("  {e}"),
            }
        }
    }
}

/// Lit « nom [n] nom [n]… ». Un nom sans nombre reçoit le reste des gorgées.
fn parse_allocation(line: &str, total: u32, players: &[String]) -> Result<Vec<(usize, u32)>, String> {
    let tokens: Vec<&str> = line
        .split(|c: char| c.is_whitespace() || c == ',' || c == ':')
        .filter(|t| !t.is_empty())
        .collect();
    let mut alloc: Vec<(usize, Option<u32>)> = Vec::new();
    for t in tokens {
        if let Ok(n) = t.parse::<u32>() {
            match alloc.last_mut() {
                Some((_, q @ None)) => *q = Some(n),
                _ => return Err(format!("« {t} » : un nombre doit suivre un nom.")),
            }
        } else {
            let i = find_by_name(players, t).ok_or(format!("joueur « {t} » inconnu ou ambigu."))?;
            alloc.push((i, None));
        }
    }
    if alloc.is_empty() {
        return Err("indiquez au moins un joueur.".into());
    }
    let given: u32 = alloc.iter().filter_map(|(_, q)| *q).sum();
    let open = alloc.iter().filter(|(_, q)| q.is_none()).count();
    let rest = total.checked_sub(given).ok_or(format!("{given} gorgées données, il n'y en a que {total}."))?;
    let alloc: Vec<(usize, u32)> = match open {
        0 if given == total => alloc.into_iter().map(|(i, q)| (i, q.unwrap())).collect(),
        0 => return Err(format!("{given} gorgées données sur {total}.")),
        1 => alloc.into_iter().map(|(i, q)| (i, q.unwrap_or(rest))).collect(),
        _ => return Err("un seul nom peut être sans nombre.".into()),
    };
    Ok(alloc)
}

#[cfg(test)]
mod tests {
    use super::parse_allocation;

    fn players() -> Vec<String> {
        ["Alice", "Bob", "Chloé"].iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn repartitions() {
        let p = players();
        assert_eq!(parse_allocation("bob", 3, &p), Ok(vec![(1, 3)]));
        assert_eq!(parse_allocation("al 1 ch 2", 3, &p), Ok(vec![(0, 1), (2, 2)]));
        assert_eq!(parse_allocation("al 1, chloé", 3, &p), Ok(vec![(0, 1), (2, 2)]));
        assert!(parse_allocation("al 1 ch 1", 3, &p).is_err());
        assert!(parse_allocation("al 5", 3, &p).is_err());
        assert!(parse_allocation("zoé", 3, &p).is_err());
        assert!(parse_allocation("2 al", 3, &p).is_err());
    }
}
