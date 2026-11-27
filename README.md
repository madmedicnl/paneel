# paneel — wat er loopt, in één scherm

Een klein dashboard voor de terminal: de klok, de post die wacht, de open taken
uit een queue-bestand, de staat van je repositories en van de machine.

```
┌ vandaag ───────────┐┌ post ────────────────┐┌ machine ───────────────────┐┌ nieuwste post ───────────────────────────┐
│08:47               ││1 ongelezen           ││load  0.83 0.78 0.70        ││2026-11-27 08:45 info@gamekeydiscounter.… │
│vr 27 nov 2026      ││3 in 24 uur           ││geheugen 4,6 / 62,6 GB      ││2026-11-26 22:05 notifications@github.co… │
│week 48             ││                      ││schijf 713G 1,9T 39%        ││…                                         │
└────────────────────┘└──────────────────────┘└────────────────────────────┘└──────────────────────────────────────────┘
┌ wat er loopt · 41 open ────────────────────────────────────────────┐┌ projecten ─────────────────────────────────────┐
│2026-11-25 - #748 window level (Brown's issue, AJ6CU) (added by m…  ││sdrcrow   main      ↑26                         │
│…                                                                  ││   2 days ago · #748: three columns that keep t…│
└────────────────────────────────────────────────────────────────────┘└────────────────────────────────────────────────┘
 q  stop    r  ververs    j/k  taken    post gehaald 1 s geleden · 08:47
```

## Toetsen

| toets | wat |
|---|---|
| `q` of `Esc` | stoppen |
| `r` | alles verversen (ook de post) |
| `j` / `k` | door de taken scrollen |

De **post** wordt elke **vijf minuten** gevraagd (één `lb --summary`, dus één
IMAP-sessie). De **repositories, de queue, het opruimlog en de machine** worden
elke **vijf seconden** opnieuw gelezen — dat is lokaal werk en hoort bij het
beeld te kloppen. `r` dwingt alles meteen, de post inbegrepen.

## Wat het laat zien

- **vandaag** — tijd, datum, weeknummer.
- **post** — de vijf nieuwste mails, met in de titel hoeveel er ongelezen zijn
  en hoeveel er in 24 uur kwam: elke vijf minuten via `lb --summary` (één
  IMAP-sessie). Een kind dat hangt krijgt vijfenveertig seconden en wordt dan
  gemeld; bij een fout blijven de laatste cijfers staan en volgt een nieuwe
  poging na een minuut.
- **machine** — load, gebruikt geheugen, schijf op `/home`, uptime.
- **nieuwste post** — de vijf nieuwste mails: afzender en onderwerp (zonder
  datum; de titel zegt hoeveel er ongelezen zijn).
- **wat er loopt** — de open punten onder een kop in een queue-bestand
  (standaard `## Now` in `~/sdrcrow/docs/internal/TODO.md`). Wat niet past
  zegt `+N meer`; een regel die "merged" zegt is afgerond werk en telt niet mee.
- **wacht op iemand** — de punten onder `## Waiting on other people`: werk dat
  niet aan jou is.
- **schijf** — per bestandssysteem een balk met hoeveel er gebruikt is; `/home`
  op dezelfde schijf als `/` wordt één keer genoemd.
- **projecten** — per repository de branch, het aantal gewijzigde bestanden
  (`±n`), hoeveel commits er nog niet gepusht (`↑n`) of nog niet binnengehaald
  (`↓n`) zijn, en de laatste commit.

## Configuratie

De indeling schaalt mee: wordt het venster smaller, dan valt eerst de machine
weg, daarna de rechterkolom; wat niet past wordt weggelaten in plaats van in
elkaar gedrukt. Bij het veranderen van de maat wordt het scherm schoongemaakt,
en `r` tekent ook vanaf een leeg scherm.

`~/.config/paneel/config.toml`, één regel per ding:

```toml
# een repository (pad ten opzichte van je home)
repo = sdrcrow
repo = letterbox

# een queue-bestand: <pad> :: <kop> :: <naam in het paneel>
todo = sdrcrow/docs/internal/TODO.md :: Now :: SDRCrow
```

Zonder config kijkt het paneel naar `sdrcrow`, `letterbox`, `sdrmagpie` en
`peepin`, en naar `## Now` in SDRCrow's TODO.

## Bouwen en installeren

```sh
cargo build --release
cp target/release/paneel ~/.local/bin/paneel
```

Het hangt alleen aan `crossterm` en `ratatui`; de post komt van `lb` in
`~/.local/bin` (of uit het `PATH`). Zonder `lb` werkt de rest gewoon door.
