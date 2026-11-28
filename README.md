# paneel — één scherm voor wat er loopt

Een dashboard en een notitieboek in de terminal. Links je notities, taken en
het kanban-bord, rechts de notitie die je leest. Daarnaast de post, de agents
die nu draaien, de machine en de staat van je repositories. Alles in Rust, met
`ratatui`. Het dashboard is een geheugensteun en overzicht, geen werkvoorraad:
liever minder blokken dan een lijst die druk geeft.

Het ontwerp en de toetsen zijn geïnspireerd op
[lazymark](https://github.com/MathiasDrizzy/lazymark) (MIT, Mathias Drizzy);
de code is opnieuw in Rust geschreven.

De schermafdrukken hieronder gebruiken Catppuccin Mocha; zonder keuze volgt
paneel je terminal (zie **Thema's**).

![paneel: het dashboard](docs/dashboard.svg)

![paneel: notities en taken](docs/notes.svg)

![paneel: het kanban-bord](docs/kanban.svg)

## Wat het laat zien

- **Dashboard** — de klok lokaal én UTC in dezelfde grote cijfers, de post
  (ongelezen en de nieuwste vijf), de **agents** die nu draaien (opencode,
  claude, codex, …) met hun map en hoe lang, de machine (load, geheugen,
  uptime en alle aangekoppelde schijven, één regel per schijf), en per repository de branch, het vuile werk en hoeveel
  commits er nog niet gepusht of binnengehaald zijn. Geen takenlijst: wat er
  loopt, niet wat er allemaal nog moet.
- **Notities** — de map als boom, een markdown-voorbeeld ernaast, en alle
  `- [ ]`-taken uit alle notities in één lijst. Een taak afvinken schrijft
  alleen die regel terug; een notitie die buiten paneel veranderde wordt nooit
  overschreven.
- **Kanban** — dezelfde taken als kaarten in kolommen. De kolom is een tag aan
  het eind van de regel (`#kb/doing`), dus het bord werkt in elke editor.
  `H`/`L` verplaatst een kaart en schrijft die ene regel terug. Een afgevinkte
  taak zonder tag staat in de laatste kolom; een open taak in de eerste.
  `a` maakt een kaart in de kolom waar je staat; hij komt in `kanban.md` in je
  notitiemap (of in het bestand dat `kanban_note` noemt). Een taak in een
  gewone notitie wordt ook een kaart zodra er een `#kb/…`-tag achter staat.
- **Datums** — `[due:: 2026-12-01]` (Dataview) en `📅 2026-12-01` (Obsidian
  Tasks) worden allebei gelezen; verlopen is rood, bijna is geel, klaar is
  groen. `Space` zet er bij het afvinken een completion-datum bij in dezelfde
  stijl als de regel al gebruikt.
- **Post** — via `lb --summary` van letterbox: één IMAP-sessie per
  vijf minuten, op een eigen thread, zodat een trage server het scherm nooit
  blokkeert. `e` opent `lb` zelf; bij terugkomst wordt de telling ververst.
- **Thema's** — standaard volgt paneel je terminal: geen eigen achtergrond,
  geen eigen RGB, maar de ANSI-kleuren en omgekeerde selectie van je thema.
  Daarnaast elf vaste palettes (Kugelwagen, Catppuccin ×3, Tokyo
  Night, Gruvbox, Nord, Dracula, One Dark, Everforest, Solarized Light), live
  te kiezen met `,` en bewaard in de configuratie. Het **Kugelwagen**-thema is gebouwd
  uit RAL 6012 `#303d3a`, RAL 3003 `#861a22` en RAL 1018 `#faca30`, met
  ivoorwit `#fffff0` en koolzwart `#1b1b1b`; waar tekstcontrast het vraagt zijn
  het rood en groen een tint lichter. De schermachtergrond is `Reset`, zodat de
  achtergrond van je terminal — en de opacity daarvan — zichtbaar blijft.
- **Muis** — het wiel scrolt door het paneel waar je staat.

## Toetsen

| Toets | Wat |
|---|---|
| `q` | stoppen |
| `Esc` of `?` | de toetsen van dit scherm (Esc sluit ze ook) |
| `r` | alles verversen, de post inbegrepen |
| `1` / `D`, `2` / `N`, `3` / `W` | dashboard, notities, kanban |
| `,` | thema kiezen |
| `j` / `k`, wiel | omlaag / omhoog (op het dashboard: door de agents) |

**Notities**

| Toets | Wat |
|---|---|
| `Tab` | volgend paneel (boom → taken → voorbeeld) |
| `Enter` | map in- of uitklappen, notitie openen, taak naar zijn notitie |
| `Space` | taak afvinken (in het takenpaneel) |
| `e` | de notitie in nano (of je eigen `editor`) |
| `d` | notitie, map of taak verwijderen (met bevestiging; notities gaan naar `.paneel-trash`) |
| `c` | nieuwe notitie |
| `T` | de dagelijkse notitie (`journal/YYYY-MM-DD.md`) |
| `/` | zoeken op naam |
| `H` | klare taken verbergen |
| `PageUp` / `PageDown` | door het voorbeeld scrollen |

**Kanban**

| Toets | Wat |
|---|---|
| `a` | een nieuwe kaart in de huidige kolom |
| `h` / `l` | vorige / volgende kolom |
| `j` / `k` | vorige / volgende kaart |
| `H` / `L` | de kaart naar de vorige / volgende kolom |
| `Space` | de kaart afvinken |
| `o` | klare kaarten verbergen |
| `e` | de notitie van de kaart bewerken |
| `d` | de kaart verwijderen (met bevestiging) |

## Installeren

```sh
cargo build --release
install -m755 target/release/paneel ~/.local/bin/paneel
```

De post komt van `lb` in `~/.local/bin` of uit het `PATH`; zonder `lb` werkt de
rest gewoon door. De notities staan standaard in `~/Documenten/notities`
(of `~/Documents/notities`, of wat `XDG_DOCUMENTS_DIR` zegt); de map wordt
aangemaakt zodra je de eerste notitie maakt.

## Configuratie

`~/.config/paneel/config.toml`, één regel per ding. Alles is optioneel.

```toml
theme = terminal                  # volgt je terminal; of `paneel --themes`
notes = ~/Documenten/notities
editor = nano                     # de standaard; `micro` kan ook
kanban_note = kanban.md           # waar `a` op het bord zijn kaarten schrijft

# een repository (pad ten opzichte van je home)
repo = sdrcrow
repo = letterbox

# kanban-kolommen (2 tot 6), in deze volgorde
column = todo:Te doen
column = doing:Bezig
column = done:Klaar

hide_done = false                 # takenpaneel
hide_done_kanban = true           # bord
mail = true                       # post ophalen
```

Zonder config kijkt paneel naar `sdrcrow`, `letterbox`, `sdrmagpie` en
`peepin`. De editor is
standaard `nano`; kies je `micro`, dan start paneel hem met
`-colorscheme terminal`, zodat hij je terminalthema volgt. Een expliciete
`-colorscheme` in `editor` wint.

## Een scherm naar de uitvoer

Voor een screenshot of een test zonder terminal:

```sh
paneel --snapshot --size 120x40 --mode dashboard
paneel --snapshot --size 100x30 --mode notes --select welkom
paneel --snapshot --mode kanban --theme tokyo-night
paneel --themes
```

`--snapshot` vraagt niets op het netwerk; `--mail` doet dat wel.

## Wat er nog niet is

Inline afbeeldingen, wikilinks volgen, een tags-paneel, sjablonen bij een nieuwe
notitie, en een CLI/MCP-laag. De notities zijn gewone markdown, dus alles wat
paneel niet doet blijft met de hand of in een andere editor te doen.

## Licentie

GPL-3.0. Het ontwerp en de toetsen zijn geïnspireerd op lazymark (MIT); de post
komt van letterbox.
