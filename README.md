# Biofilmussy

Biofilmussy is a Rust-powered GitHub Action and CLI that turns ordinary kitchen-surface records into a microbial surface ecology report. It distinguishes transient mess from persistent habitat by scoring moisture duration, nutrient residue, roughness/crevices, repeated inoculation, transfer paths, sanitizer dwell time, drying pressure, and replacement thresholds.

It is deliberately conservative: Biofilmussy does **not** diagnose pathogens, promise sterilization, or invent chemical concentrations. It teaches household process: remove nutrients, add shear, keep material-appropriate sanitizer wet for the label contact time, dry aggressively, stop raw-to-ready transfer, and replace porous shelter when needed.

## Why this exists

Flat cleaning checklists treat a damp sponge, a dry counter, a scarred raw-poultry board, and a refrigerator gasket as equivalent chores. Biofilmussy models the kitchen as small surface habitats so households, roommates, and parents can see *why* drying a sponge or retiring a grooved board may matter more than another quick spray.

## GitHub Action usage

Add JSON fixture files to `.biofilm/surfaces.json` and `.biofilm/events.json`, then run the local action:

```yaml
name: Biofilm Report
on: [push, workflow_dispatch]
jobs:
  biofilm:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: mojomast/biofilmussy@main
        with:
          input: .biofilm
          output: BIOFILM-REPORT.md
      - uses: actions/upload-artifact@v4
        with:
          name: biofilm-report
          path: BIOFILM-REPORT.md
```

## Local CLI usage

```bash
cargo install --git https://github.com/mojomast/biofilmussy
biofilmussy --init-sample --input .biofilm
biofilmussy --input .biofilm --output BIOFILM-REPORT.md
biofilmussy --input .biofilm --output report.json --format json
```

Without `--input`, the CLI runs a built-in raw-protein-night sample.

## Input model

`surfaces.json` contains kitchen objects:

```json
[
  {
    "id": "sponge",
    "name": "Sink sponge",
    "object_type": "sponge",
    "material": "cellulose",
    "roughness": "porous",
    "food_contact": false,
    "dishwasher_safe": false,
    "heat_safe": false,
    "sanitizer_safe": true,
    "moisture": {
      "drying_speed": "stays_damp",
      "enclosed": false,
      "ventilation": false,
      "standing_water": true,
      "observed_damp_minutes": 480
    },
    "contacts": ["counter", "plate"]
  }
]
```

`events.json` contains residue, transfer, cleanup, and safety information:

```json
[
  {
    "surface_id": "board",
    "residue": "raw poultry protein",
    "raw_animal_food": true,
    "ready_to_eat": false,
    "moisture_minutes_added": 30,
    "transfer_to": ["sponge"],
    "cleanup": {
      "action": "spray and immediate wipe",
      "shear_level": 1,
      "sanitizer": true,
      "contact_time_seconds": 10,
      "required_contact_seconds": 60,
      "kept_wet": false,
      "dried_minutes": 5,
      "airflow": true
    },
    "safety_flags": []
  }
]
```

You may also provide one `biofilm-plan.json` with `{ "surfaces": [...], "events": [...] }`.

## Report sections

- **Surface Ecology Board**: transient, residue-prone, moisture-prone, reservoir-watch, sanitize-now, replace/retire, or safety-escalation.
- **Top Reservoir Risks**: the sponge/cloth/drain/gasket/board-like objects most likely to re-seed other surfaces.
- **Contact-Time Checklist**: visible soil removal, material compatibility, wet dwell time, label-aware rinse, and drying.
- **Transfer-Path Warnings**: raw-to-ready and high-nutrient chains such as board → sponge → plate.
- **Safety Boundaries**: conservative routing for flooding, sewage, extensive mold, high-risk households, or chemical misuse.
- **Habit Fixtures**: raw protein night, produce wash day, weekly gasket check, dishcloth rotation, and board scar retirement review.

## Development

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo test
cargo run -- --input fixtures/raw_protein_night --output /tmp/BIOFILM-REPORT.md
```

## Safety notes

Biofilmussy is an educational planning aid, not a lab test or medical/public-health authority. Follow product labels, do not mix cleaners, and use authoritative food-safety guidance for high-risk medical contexts, flooding, sewage, or extensive mold.
