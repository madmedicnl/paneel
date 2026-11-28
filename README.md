# paneel — één scherm voor wat er loopt

Een dashboard en een notitieboek in de terminal. Links je notities, taken en
het kanban-bord, rechts de notitie die je leest. Daarnaast de post, de machine,
de queue en de staat van je repositories. Alles in Rust, met `ratatui`.

Het ontwerp en de toetsen zijn geïnspireerd op
[lazymark](https://github.com/MathiasDrizzy/lazymark) (MIT, Mathias Drizzy);
de code is opnieuw in Rust geschreven.

```
╭ vandaag ─────────────╮╭ post · 2 ongelezen · 7 in 24 uur ──────────────────────────────╮╭ machine · up 3d 4u ────────╮
│  █ ███     █ █ ███   ││15:43 nieuwsbrief@…   Black Friday Weekend                      ││load     0.63 0.73 0.66     │
│  █ █    █  █ █ █ █   ││14:11 info@…          Speciaal voor jou geselecteerd             ││geheugen 5.5 / 62.6 GB      │
│  █ ███     ███ ███   ││14:03 help@…          Santa's been a bad influence              ││                            │
│  █   █  █    █ █ █   ││13:20 no-reply@…      Jouw favoriete item is afgeprijsd          ││/    ████░░░░░░░  45%       │
│  █ ███       █ ███   ││11:07 no-reply@…      Je bon voor je bestelling                 ││                            │
│za 28 nov 2026        ││                                                                ││                            │
│week 48               ││                                                                ││                            │
╰──────────────────────╯╰────────────────────────────────────────────────────────────────╯╰────────────────────────────╯
╭ wat er loopt · SDRCrow · 4 open ───────────────────────────────────╮╭ projecten ─────────────────────────────────────╮
│▸ Zoomvenster: het tweede watervalvenster afmaken                   ││sdrcrow   main       ↑3                          │
│  Brown-poort: de nieuwste commits overnemen                         ││   2026-11-28 · The marker moves past #748        │
│  Kaartborden: de kolommen in de configuratie                        ││letterbox master     schoon                      │
│  Post: lb --summary blijft de enige netwerkstap                     ││   2026-11-27 · --summary, one session            │
╰────────────────────────────────────────────────────────────────────╯╰────────────────────────────────────────────────╯
╭ wacht op iemand · 1 ───────────────────────────────────────────────╮╭ schijf ────────────────────────────────────────╮
│· upstream: antwoord op de pull request                             ││/    ███████░░░░░░░░░  45%                       │
╰────────────────────────────────────────────────────────────────────╯╰────────────────────────────────────────────────╯
 1 dashboard  2 notities  3 kanban │  j/k taken   e post   r ververs   ? toetsen       post 2 min · 15:49
```

```
╭ notities · 7 ────────────────────────╮╭ welkom.md ───────────────────────────────────────────────╮
│  ▾ journal                           ││Welkom bij paneel                                         │
│    · 2026-11-28.md                   ││                                                          │
│  ▾ werk                              ││Een dashboard en een notitieboek in dezelfde terminal.    │
│    · plan.md                         ││                                                          │
│▌ · welkom.md                         ││Vandaag                                                   │
│                                      ││                                                          │
│                                      ││☑ de post lezen                                           │
│                                      ││☐ het dashboard bekijken                                  │
│                                      ││☐ de notities ordenen                                     │
│                                      ││                                                          │
╰──────────────────────────────────────╯╰──────────────────────────────────────────────────────────╯
╭ taken · 4 ───────────────────────────╮
│▌ ☑ de post lezen                     │
│  ☐ het dashboard bekijken 29/11      │
│  ☐ de notities ordenen               │
│  ☐ dit later doen 05/12              │
╰──────────────────────────────────────╯
 1 dashboard  2 notities  3 kanban │  Tab paneel  Space taak  e bewerk  c nieuw  / zoek    post 2 min · 15:49
```

## Wat het laat zien

- **Dashboard** — de klok, de post (ongelezen en de nieuwste vijf), load,
  geheugen, schijf, de open punten uit een queue-bestand, de punten waar je op
  iemand wacht, en per repository de branch, het vuile werk en hoeveel commits
  er nog niet gepusht of binnengehaald zijn.
- **Notities** — de map als boom, een markdown-voorbeeld ernaast, en alle
  `- [ ]`-taken uit alle notities in één lijst. Een taak afvinken schrijft
  alleen die regel terug; een notitie die buiten paneel veranderde wordt nooit
  overschreven.
- **Kanban** — dezelfde taken als kaarten in kolommen. De kolom is een tag aan
  het eind van de regel (`#kb/doing`), dus het bord werkt in elke editor.
  `H`/`L` verplaatst een kaart en schrijft die ene regel terug.
- **Datums** — `[due:: 2026-12-01]` (Dataview) en `📅 2026-12-01` (Obsidian
  Tasks) worden allebei gelezen; verlopen is rood, bijna is geel, klaar is
  groen. `Space` zet er bij het afvinken een completion-datum bij in dezelfde
  stijl als de regel al gebruikt.
- **Post** — via `lb --summary` van letterbox: één IMAP-sessie per
  vijf minuten, op een eigen thread, zodat een trage server het scherm nooit
  blokkeert. `e` opent `lb` zelf; bij terugkomst wordt de telling ververst.
- **Thema's** — tien palettes (Catppuccin ×3, Tokyo Night, Gruvbox, Nord,
  Dracula, One Dark, Everforest, Solarized Light), live te kiezen met `,` en
  bewaard in de configuratie.
- **Muis** — het wiel scrolt door het paneel waar je staat.

## Toetsen

| Toets | Wat |
|---|---|
| `q` / `Esc` | stoppen (Esc gaat eerst terug naar het dashboard) |
| `r` | alles verversen, de post inbegrepen |
| `1` / `D`, `2` / `N`, `3` / `W` | dashboard, notities, kanban |
| `,` | thema kiezen |
| `?` | de toetsen van dit scherm |
| `j` / `k`, wiel | omlaag / omhoog |

**Notities**

| Toets | Wat |
|---|---|
| `Tab` | volgend paneel (boom → taken → voorbeeld) |
| `Enter` | map in- of uitklappen, notitie openen, taak naar zijn notitie |
| `Space` | taak afvinken (in het takenpaneel) |
| `e` | de notitie in `$EDITOR` |
| `c` | nieuwe notitie |
| `T` | de dagelijkse notitie (`journal/YYYY-MM-DD.md`) |
| `/` | zoeken op naam |
| `H` | klare taken verbergen |
| `PageUp` / `PageDown` | door het voorbeeld scrollen |

**Kanban**

| Toets | Wat |
|---|---|
| `h` / `l` | vorige / volgende kolom |
| `j` / `k` | vorige / volgende kaart |
| `H` / `L` | de kaart naar de vorige / volgende kolom |
| `Space` | de kaart afvinken |
| `o` | klare kaarten verbergen |
| `e` | de notitie van de kaart bewerken |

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
theme = catppuccin-mocha          # zie `paneel --themes`
notes = ~/Documenten/notities
editor = micro                    # of $VISUAL / $EDITOR

# een repository (pad ten opzichte van je home)
repo = sdrcrow
repo = letterbox

# een queue-bestand: <pad> :: <kop> :: <naam in het paneel>
todo = sdrcrow/docs/internal/TODO.md :: Now :: SDRCrow

# kanban-kolommen (2 tot 6), in deze volgorde
column = todo:Te doen
column = doing:Bezig
column = done:Klaar

hide_done = false                 # takenpaneel
hide_done_kanban = true           # bord
mail = true                       # post ophalen
```

Zonder config kijkt paneel naar `sdrcrow`, `letterbox`, `sdrmagpie` en
`peepin`, en naar `## Now` in SDRCrow's `docs/internal/TODO.md`.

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
