# MFMG — Mon foie est mon glaive

Moteur du jeu et version terminal, avec de vrais GoDice (crate [`kybos`](https://crates.io/crates/kybos)) ou en simulation.
Les règles sources sont dans [`idea/`](idea/).

## Lancer

```sh
cargo run --release -- -j Alice,Bob,Chloé          # avec 3 GoDice (Bluetooth)
cargo run --release -- --sim -j Alice,Bob,Chloé    # sans dés : saisie clavier, Entrée = hasard
cargo run --release -- --sim --sans-duel-meme-jet  # noms demandés au démarrage
cargo test                                          # tests du moteur
```

Sans Bluetooth à la compilation : `cargo build --no-default-features` (simulation seule).

**GoDice** : le programme cherche 3 dés pendant 30 s (secouez-les pour les réveiller), les connecte, fait clignoter les 3 dés en blanc (5 éclats) pour signaler qu'ils sont prêts, puis fait
clignoter le dé ★ en orange (pulse LED). Il clignote à chaque jet complet attendu et s'éteint une fois le jet
lu ; les 2 dés classiques restent éteints. Un jet complet est lu quand les 3 dés sont immobiles ; un jet à 1 dé prend le premier dé
immobilisé. Un dé penché doit être relancé.

**Commandes entre deux jets** : Entrée (lancer), `roles`, `stats`, `trinque <joueur>` (bouton de la Catin),
`paires on|off` (duel « même jet consécutif »), `aide`, `fin` (stats affichées et enregistrées dans
`mfmg-stats-<horodatage>.json`).

## Organisation

| Crate | Rôle |
|---|---|
| `crates/mfmg-core` | `rules.rs` (table des jets, repris de `idea/lib.rs`), `game.rs` (état de la partie, rôles, duels, gorgées), `io.rs` (traits `Dice` et `Ui`) |
| `crates/mfmg-cli` | binaire `mfmg` : terminal, dés simulés, GoDice via kybos |

Le moteur est synchrone et ne connaît que les traits `Dice` et `Ui` : une future appli (téléphones) n'aura qu'à
les implémenter.

## Règles validées (précisions)

Cas que la fiche de règles ne tranchait pas, validés avec l'auteur :

- **Duel** : 1 dé chacun, le plus bas perd et boit la différence (× ★ pour le duel de Dieu, en sec pour le duel
  d'Aubergiste). Égalité : manche suivante ×2, puis ×3… Le gagnant obtient ou garde le rôle.
- **Même jet consécutif** : toute paire identique (ex. 1-4 puis 1-4) déclenche un duel entre les deux joueurs,
  avant les effets du jet. Désactivable (`paires off` ou `--sans-duel-meme-jet`).
- **Prisonnier qui refait 2-3** : il sort de prison (3-X, boit ★) puis rentre aussitôt (boit ★) : il boit ★ deux
  fois et reste Prisonnier.
- **Attaque sans Dieu** : on désigne les 2 joueurs les plus rapides ; duel à 1 dé, le perdant boit ★.
- **Cul sec et « en sec »** : comptés à part des gorgées dans les stats.
- **Pouvoirs** : le moteur demande au joueur concerné au bon moment (Entrée = refuser).
- **Rejouer un rôle qu'on a déjà** : le jet ne fait rien → boit ★. 5-6 en étant déjà Dragon : boit ★ et distribue
  quand même 5.
- Rôle refusé (Héros étant Dieu, Écuyer sans Héros, 2e Prisonnier, Princesse sans Héros) → boit ★.
- **Prisonnier** : boit 1 par 3 visible sur les 3 dés de chaque jet complet (★ compris), y compris sur le jet
  qui le fait sortir.
- **Écuyer / Apprenti** : réaction en chaîne. L'Écuyer boit avec le Héros, l'Apprenti recopie toutes les gorgées
  des autres, Écuyer compris. L'Écuyer ne suit le Héros qu'une fois par chaîne, pour qu'un Apprenti qui est aussi
  Héros ne boive pas sans fin.
- **Dragon, Princesse, Impératrice** : la question est posée quand ils doivent boire au moins 2 gorgées. Moitié =
  arrondie à l'inférieur. Les gorgées soufflées ou données ne redéclenchent pas ces pouvoirs (l'Écuyer et
  l'Apprenti suivent quand même).
- **Oracle hors attaque** : peut prédire chaque jet à 1 dé du Héros (duels) ; juste → distribue ★, raté → boit
  l'écart. **Pendant l'attaque** : dévie le dé de 1 vers la prédiction ; « correcte » = résultat final égal à la
  prédiction → distribue la prédiction.
- **Héros 2-3 pendant l'attaque** : le Héros boit ★ et Dieu distribue ★. Sans Héros (ou Héros = Dieu), Dieu
  gagne et distribue ★.
- **Devin** : modifie un dé (★ compris) de ±1 sur chaque jet complet, y compris pour former ou casser un brelan.
- **Gourgandine** : s'interpose sur toute distribution sauf la sienne, y compris celles de Dieu, de l'Oracle et
  du Démon.
- **Aubergiste** : ±1 par joueur ciblé, appliqué après la répartition.
- **Clochard → Héros** : refusé si le joueur est Dieu (sans boire).
- Une distribution peut cibler le distributeur lui-même.
