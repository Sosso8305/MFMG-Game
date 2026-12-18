//! Arrêt propre : Ctrl+C ou fin d'entrée éteignent et déconnectent les dés avant de quitter.
//!
//! `std::process::exit` ne lance pas les destructeurs : le nettoyage des dés est donc
//! enregistré ici et exécuté explicitement par [`exit`].

use std::sync::{Mutex, OnceLock};

type Cleanup = Box<dyn Fn() + Send + Sync>;

static CLEANUP: OnceLock<Cleanup> = OnceLock::new();
static EXITING: Mutex<()> = Mutex::new(());

/// Enregistre le nettoyage à faire avant de quitter (un seul, le premier enregistré).
#[cfg_attr(not(feature = "godice"), allow(dead_code))]
pub fn on_exit(cleanup: impl Fn() + Send + Sync + 'static) {
    let _ = CLEANUP.set(Box::new(cleanup));
}

/// Installe le gestionnaire Ctrl+C.
pub fn install_ctrl_c() {
    let installed = ctrlc::set_handler(|| {
        println!("\nCtrl+C : arrêt du jeu.");
        exit(130);
    });
    if let Err(e) = installed {
        eprintln!("(gestionnaire Ctrl+C non installé : {e})");
    }
}

/// Fait le nettoyage, puis quitte. Si deux fils appellent en même temps (Ctrl+C pendant une
/// saisie, par exemple), le second attend que le premier ait fini et que le programme se ferme.
pub fn exit(code: i32) -> ! {
    let _guard = EXITING.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(cleanup) = CLEANUP.get() {
        cleanup();
    }
    std::process::exit(code)
}
