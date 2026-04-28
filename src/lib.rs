use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Roughness {
    Smooth,
    LightScratches,
    Grooved,
    Porous,
    Creviced,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum DryingSpeed {
    Fast,
    Moderate,
    Slow,
    StaysDamp,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MoistureState {
    pub drying_speed: DryingSpeed,
    #[serde(default)]
    pub enclosed: bool,
    #[serde(default)]
    pub ventilation: bool,
    #[serde(default)]
    pub standing_water: bool,
    #[serde(default)]
    pub observed_damp_minutes: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Surface {
    pub id: String,
    pub name: String,
    pub object_type: String,
    pub material: String,
    pub roughness: Roughness,
    pub food_contact: bool,
    #[serde(default)]
    pub dishwasher_safe: bool,
    #[serde(default)]
    pub heat_safe: bool,
    #[serde(default)]
    pub sanitizer_safe: bool,
    pub moisture: MoistureState,
    #[serde(default)]
    pub contacts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cleanup {
    pub action: String,
    #[serde(default)]
    pub shear_level: u8,
    #[serde(default)]
    pub sanitizer: bool,
    #[serde(default)]
    pub contact_time_seconds: u32,
    #[serde(default)]
    pub required_contact_seconds: u32,
    #[serde(default)]
    pub kept_wet: bool,
    #[serde(default)]
    pub dried_minutes: u32,
    #[serde(default)]
    pub airflow: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UseEvent {
    pub surface_id: String,
    pub residue: String,
    #[serde(default)]
    pub raw_animal_food: bool,
    #[serde(default)]
    pub ready_to_eat: bool,
    #[serde(default)]
    pub moisture_minutes_added: u32,
    #[serde(default)]
    pub transfer_to: Vec<String>,
    #[serde(default)]
    pub cleanup: Option<Cleanup>,
    #[serde(default)]
    pub safety_flags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KitchenPlan {
    pub surfaces: Vec<Surface>,
    #[serde(default)]
    pub events: Vec<UseEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EcologyBand {
    Transient,
    ResidueProne,
    MoistureProne,
    ReservoirWatch,
    SanitizeNow,
    ReplaceOrRetire,
    SafetyEscalation,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SurfaceAssessment {
    pub surface_id: String,
    pub surface_name: String,
    pub persistence_score: f32,
    pub reservoir_score: f32,
    pub band: EcologyBand,
    pub rationales: Vec<String>,
    pub recommendations: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferWarning {
    pub source: String,
    pub destination: String,
    pub severity: String,
    pub rationale: String,
    pub recommendation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SafetyNotice {
    pub flag: String,
    pub guidance: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Report {
    pub assessments: Vec<SurfaceAssessment>,
    pub top_reservoirs: Vec<SurfaceAssessment>,
    pub transfer_warnings: Vec<TransferWarning>,
    pub safety_notices: Vec<SafetyNotice>,
    pub habit_fixtures: Vec<String>,
}

pub fn load_plan(path: &Path) -> Result<KitchenPlan> {
    if path.is_file() {
        let txt =
            fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        return Ok(serde_json::from_str(&txt).context("parsing kitchen plan JSON")?);
    }
    let plan_path = path.join("biofilm-plan.json");
    if plan_path.exists() {
        let txt = fs::read_to_string(&plan_path)
            .with_context(|| format!("reading {}", plan_path.display()))?;
        return Ok(serde_json::from_str(&txt).context("parsing biofilm-plan.json")?);
    }
    let surfaces_path = path.join("surfaces.json");
    let events_path = path.join("events.json");
    let surfaces_txt = fs::read_to_string(&surfaces_path)
        .with_context(|| format!("reading {}", surfaces_path.display()))?;
    let events_txt = fs::read_to_string(&events_path)
        .with_context(|| format!("reading {}", events_path.display()))?;
    Ok(KitchenPlan {
        surfaces: serde_json::from_str(&surfaces_txt).context("parsing surfaces.json")?,
        events: serde_json::from_str(&events_txt).context("parsing events.json")?,
    })
}

pub fn analyze(plan: &KitchenPlan) -> Report {
    let mut by_surface: HashMap<&str, Vec<&UseEvent>> = HashMap::new();
    for event in &plan.events {
        by_surface.entry(&event.surface_id).or_default().push(event);
    }
    let surface_names: HashMap<&str, &str> = plan
        .surfaces
        .iter()
        .map(|s| (s.id.as_str(), s.name.as_str()))
        .collect();
    let mut contact_in: HashMap<&str, u32> = HashMap::new();
    for event in &plan.events {
        for dest in &event.transfer_to {
            *contact_in.entry(dest.as_str()).or_default() += 1;
        }
    }

    let mut assessments = Vec::new();
    for surface in &plan.surfaces {
        let events = by_surface
            .get(surface.id.as_str())
            .cloned()
            .unwrap_or_default();
        let assessment = assess_surface(
            surface,
            &events,
            *contact_in.get(surface.id.as_str()).unwrap_or(&0),
        );
        assessments.push(assessment);
    }
    assessments.sort_by(|a, b| {
        b.persistence_score
            .partial_cmp(&a.persistence_score)
            .unwrap()
    });

    let mut top_reservoirs = assessments.clone();
    top_reservoirs.sort_by(|a, b| b.reservoir_score.partial_cmp(&a.reservoir_score).unwrap());
    top_reservoirs.truncate(3);

    let mut transfer_warnings = Vec::new();
    for event in &plan.events {
        if event.raw_animal_food || high_nutrient(&event.residue) {
            for dest in &event.transfer_to {
                let source = surface_names
                    .get(event.surface_id.as_str())
                    .copied()
                    .unwrap_or(event.surface_id.as_str())
                    .to_string();
                let destination = surface_names
                    .get(dest.as_str())
                    .copied()
                    .unwrap_or(dest.as_str())
                    .to_string();
                let raw_to_ready = plan
                    .events
                    .iter()
                    .any(|e| e.surface_id == *dest && e.ready_to_eat);
                let severity = if event.raw_animal_food && raw_to_ready {
                    "high"
                } else if event.raw_animal_food {
                    "medium"
                } else {
                    "watch"
                };
                transfer_warnings.push(TransferWarning {
                    source,
                    destination,
                    severity: severity.to_string(),
                    rationale: format!("{} residue can move through a contact chain before drying or sanitation is complete", event.residue),
                    recommendation: "Stop the transfer path: clean/sanitize the source, separate ready-food zones, then dry tools with airflow.".to_string(),
                });
            }
        }
    }

    let mut safety_flags = BTreeSet::new();
    for event in &plan.events {
        for flag in &event.safety_flags {
            safety_flags.insert(flag.to_lowercase());
        }
    }
    let safety_notices = safety_flags
        .into_iter()
        .map(|flag| SafetyNotice {
            guidance: safety_guidance(&flag),
            flag,
        })
        .collect();

    let habit_fixtures = vec![
        "raw protein night: separate board/knife flow, complete dwell-time sanitizer, and retire sponge from counter wiping".to_string(),
        "produce wash day: remove soil/nutrients from sink basin and dry the splash zone".to_string(),
        "weekly gasket check: disassemble, scrub seams, dry open, and replace cracked pieces".to_string(),
        "dishcloth rotation: rotate to a dry cloth before damp duration becomes a habitat".to_string(),
        "board scar retirement review: replace deeply grooved boards that cannot be scrubbed or sanitized effectively".to_string(),
    ];

    Report {
        assessments,
        top_reservoirs,
        transfer_warnings,
        safety_notices,
        habit_fixtures,
    }
}

fn assess_surface(
    surface: &Surface,
    events: &[&UseEvent],
    inbound_contacts: u32,
) -> SurfaceAssessment {
    let mut score = 0.0_f32;
    let mut reservoir = 0.0_f32;
    let mut rationales = Vec::new();
    let mut recommendations = Vec::new();

    let moisture = moisture_score(&surface.moisture);
    if moisture > 0.0 {
        rationales.push(format!(
            "moisture persistence contributes {:.1} points",
            moisture
        ));
    }
    score += moisture;
    reservoir += moisture * 0.8;

    let rough = roughness_score(&surface.roughness);
    if rough > 0.0 {
        rationales.push(format!(
            "roughness/crevices shelter residue for {:.1} points",
            rough
        ));
    }
    score += rough;
    reservoir += rough * 0.7;

    if surface.food_contact {
        score += 0.8;
        rationales.push("food-contact surface raises consequence of transfer".to_string());
    }
    if surface.moisture.enclosed {
        recommendations.push(
            "Open or disassemble the surface so drying pressure can reach seams/gaskets."
                .to_string(),
        );
    }
    if surface.moisture.standing_water {
        recommendations.push(
            "Remove standing water first; drying can be more valuable than another quick wipe."
                .to_string(),
        );
    }

    let mut sanitizer_invalid = false;
    let mut raw_transfer = false;
    for event in events {
        let nutrient = nutrient_score(&event.residue);
        if nutrient > 0.0 {
            rationales.push(format!("{} residue adds nutrient load", event.residue));
        }
        score += nutrient;
        if event.raw_animal_food {
            score += 3.0;
            raw_transfer = true;
            rationales.push(
                "raw animal-food contact requires immediate clean/sanitize sequencing".to_string(),
            );
        }
        score += (event.moisture_minutes_added as f32 / 60.0).min(2.0);
        if !event.transfer_to.is_empty() {
            score += 0.6 * event.transfer_to.len() as f32;
            reservoir += 0.8 * event.transfer_to.len() as f32;
        }
        if let Some(cleanup) = &event.cleanup {
            if cleanup.shear_level >= 3 {
                score -= 1.2;
                rationales.push("scrubbing/shear removes conditioning film and matrix".to_string());
            }
            if cleanup.dried_minutes >= 60 && cleanup.airflow {
                score -= 1.5;
                reservoir -= 1.0;
                rationales.push("airflow plus dry time adds desiccation pressure".to_string());
            }
            if cleanup.sanitizer {
                if sanitizer_valid(cleanup, surface) {
                    score -= 2.0;
                    rationales.push("sanitizer dwell time was satisfied while wet".to_string());
                } else {
                    sanitizer_invalid = true;
                    score += 1.0;
                    rationales.push(
                        "sanitizer was wiped early, dried too soon, or mismatched to material"
                            .to_string(),
                    );
                }
            }
        }
    }

    reservoir += inbound_contacts as f32 * 0.6;
    if surface.object_type.contains("sponge")
        || surface.object_type.contains("cloth")
        || surface.object_type.contains("drain")
        || surface.object_type.contains("gasket")
    {
        reservoir += 2.0;
        rationales.push(
            "object type is a plausible reservoir that can re-seed other surfaces".to_string(),
        );
    }
    if reservoir > 5.0 {
        recommendations.push("Treat this as a reservoir: dry aggressively, heat/dishwasher if safe, or replace if odor/porosity persists.".to_string());
    }
    if sanitizer_invalid {
        recommendations.push("Repeat sanitizing only after visible soil is removed; keep the surface wet for the label dwell time.".to_string());
    }
    if raw_transfer {
        recommendations.push("Use a raw-to-ready sequence break: separate board/knife, wash hands/handles, then sanitize and dry.".to_string());
    }
    if score > 7.5 && rough > 2.0 && !surface.dishwasher_safe && !surface.heat_safe {
        recommendations.push("Consider replacement because sheltering material cannot receive high-shear heat or dishwasher treatment.".to_string());
    }
    if recommendations.is_empty() {
        recommendations.push("Remove visible nutrients, keep airflow around the item, and monitor after high-moisture use.".to_string());
    }

    let score = score.clamp(0.0, 12.0);
    let reservoir = reservoir.clamp(0.0, 12.0);
    let band = classify(score, reservoir, raw_transfer, sanitizer_invalid, events);
    SurfaceAssessment {
        surface_id: surface.id.clone(),
        surface_name: surface.name.clone(),
        persistence_score: round1(score),
        reservoir_score: round1(reservoir),
        band,
        rationales: dedupe(rationales),
        recommendations: dedupe(recommendations),
    }
}

fn moisture_score(m: &MoistureState) -> f32 {
    let mut s = match m.drying_speed {
        DryingSpeed::Fast => 0.0,
        DryingSpeed::Moderate => 1.0,
        DryingSpeed::Slow => 2.0,
        DryingSpeed::StaysDamp => 3.2,
    };
    if m.enclosed {
        s += 1.0;
    }
    if !m.ventilation {
        s += 0.8;
    }
    if m.standing_water {
        s += 1.4;
    }
    s + (m.observed_damp_minutes as f32 / 120.0).min(2.0)
}

fn roughness_score(r: &Roughness) -> f32 {
    match r {
        Roughness::Smooth => 0.0,
        Roughness::LightScratches => 0.8,
        Roughness::Grooved => 1.8,
        Roughness::Porous => 2.2,
        Roughness::Creviced => 2.6,
    }
}

fn nutrient_score(residue: &str) -> f32 {
    let r = residue.to_lowercase();
    if r.contains("raw") || r.contains("poultry") || r.contains("meat") || r.contains("seafood") {
        2.4
    } else if r.contains("dairy") || r.contains("fat") || r.contains("protein") || r.contains("pet")
    {
        1.8
    } else if r.contains("starch") || r.contains("sugar") || r.contains("soil") {
        1.2
    } else if r.contains("crumb") || r.contains("soap") {
        0.7
    } else {
        0.2
    }
}

fn high_nutrient(residue: &str) -> bool {
    nutrient_score(residue) >= 1.2
}

fn sanitizer_valid(cleanup: &Cleanup, surface: &Surface) -> bool {
    cleanup.sanitizer
        && surface.sanitizer_safe
        && cleanup.kept_wet
        && cleanup.required_contact_seconds > 0
        && cleanup.contact_time_seconds >= cleanup.required_contact_seconds
}

fn classify(
    score: f32,
    reservoir: f32,
    raw_transfer: bool,
    sanitizer_invalid: bool,
    events: &[&UseEvent],
) -> EcologyBand {
    if events.iter().any(|e| {
        e.safety_flags.iter().any(|f| {
            matches!(
                f.to_lowercase().as_str(),
                "sewage" | "flood" | "extensive_mold" | "chemical_misuse"
            )
        })
    }) {
        EcologyBand::SafetyEscalation
    } else if score >= 9.0 || reservoir >= 9.0 {
        EcologyBand::ReplaceOrRetire
    } else if raw_transfer || sanitizer_invalid || score >= 7.0 {
        EcologyBand::SanitizeNow
    } else if reservoir >= 5.5 {
        EcologyBand::ReservoirWatch
    } else if score >= 4.5 {
        EcologyBand::MoistureProne
    } else if score >= 2.0 {
        EcologyBand::ResidueProne
    } else {
        EcologyBand::Transient
    }
}

fn safety_guidance(flag: &str) -> String {
    match flag {
        "sewage" | "flood" => "Do not rely on household heuristics after sewage or flood exposure; follow local public-health or professional remediation guidance.".to_string(),
        "extensive_mold" => "Visible extensive mold on porous kitchen items should be handled conservatively; replace porous items and seek authoritative guidance for structural growth.".to_string(),
        "immunocompromised" | "pregnancy" | "infant" | "elderly" => "Use conservative food-safety practices and authoritative sources because household risk tolerance is lower.".to_string(),
        "chemical_misuse" => "Never mix cleaners or invent concentrations; follow product labels and ventilate.".to_string(),
        _ => "Use conservative kitchen hygiene guidance and verify against authoritative food-safety sources.".to_string(),
    }
}

fn dedupe(items: Vec<String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for item in items {
        if seen.insert(item.clone()) {
            out.push(item);
        }
    }
    out
}

fn round1(v: f32) -> f32 {
    (v * 10.0).round() / 10.0
}

pub fn render_markdown(report: &Report) -> String {
    let mut out = String::new();
    out.push_str("# Biofilm Kitchen Hygiene Report\n\n");
    out.push_str("Biofilm uses household surface ecology heuristics. It does not diagnose pathogens, promise sterilization, or replace food-safety/public-health guidance.\n\n");
    out.push_str("## Surface Ecology Board\n\n");
    out.push_str(
        "| Surface | Band | Persistence | Reservoir | Top rationale |\n|---|---:|---:|---:|---|\n",
    );
    for a in &report.assessments {
        out.push_str(&format!(
            "| {} | {:?} | {:.1} | {:.1} | {} |\n",
            a.surface_name,
            a.band,
            a.persistence_score,
            a.reservoir_score,
            a.rationales.first().cloned().unwrap_or_default()
        ));
    }
    out.push_str("\n## Top Reservoir Risks\n\n");
    for (i, a) in report.top_reservoirs.iter().enumerate() {
        out.push_str(&format!(
            "{}. **{}** — reservoir {:.1}, persistence {:.1}. {}\n",
            i + 1,
            a.surface_name,
            a.reservoir_score,
            a.persistence_score,
            a.recommendations.first().cloned().unwrap_or_default()
        ));
    }
    out.push_str("\n## Contact-Time Checklist\n\n- Remove visible food/soil first.\n- Apply only a material-appropriate food-safe sanitizer.\n- Keep the surface wet for the label dwell time; wiping early counts as partial only.\n- Rinse only if the label requires it, then dry with airflow.\n\n");
    if !report.transfer_warnings.is_empty() {
        out.push_str("## Transfer-Path Warnings\n\n");
        for w in &report.transfer_warnings {
            out.push_str(&format!(
                "- **{} → {}** [{}]: {} {}\n",
                w.source, w.destination, w.severity, w.rationale, w.recommendation
            ));
        }
        out.push('\n');
    }
    if !report.safety_notices.is_empty() {
        out.push_str("## Safety Boundaries\n\n");
        for n in &report.safety_notices {
            out.push_str(&format!("- **{}**: {}\n", n.flag, n.guidance));
        }
        out.push('\n');
    }
    out.push_str("## Habit Fixtures\n\n");
    for h in &report.habit_fixtures {
        out.push_str(&format!("- {}\n", h));
    }
    out
}

pub fn sample_plan() -> KitchenPlan {
    KitchenPlan {
        surfaces: vec![
            Surface {
                id: "board".into(),
                name: "Scarred cutting board".into(),
                object_type: "cutting_board".into(),
                material: "plastic".into(),
                roughness: Roughness::Grooved,
                food_contact: true,
                dishwasher_safe: true,
                heat_safe: false,
                sanitizer_safe: true,
                moisture: MoistureState {
                    drying_speed: DryingSpeed::Moderate,
                    enclosed: false,
                    ventilation: true,
                    standing_water: false,
                    observed_damp_minutes: 45,
                },
                contacts: vec!["sponge".into()],
            },
            Surface {
                id: "sponge".into(),
                name: "Sink sponge".into(),
                object_type: "sponge".into(),
                material: "cellulose".into(),
                roughness: Roughness::Porous,
                food_contact: false,
                dishwasher_safe: false,
                heat_safe: false,
                sanitizer_safe: true,
                moisture: MoistureState {
                    drying_speed: DryingSpeed::StaysDamp,
                    enclosed: false,
                    ventilation: false,
                    standing_water: true,
                    observed_damp_minutes: 480,
                },
                contacts: vec!["counter".into(), "plate".into()],
            },
            Surface {
                id: "plate".into(),
                name: "Ready-food plate".into(),
                object_type: "plate".into(),
                material: "ceramic".into(),
                roughness: Roughness::Smooth,
                food_contact: true,
                dishwasher_safe: true,
                heat_safe: true,
                sanitizer_safe: true,
                moisture: MoistureState {
                    drying_speed: DryingSpeed::Fast,
                    enclosed: false,
                    ventilation: true,
                    standing_water: false,
                    observed_damp_minutes: 5,
                },
                contacts: vec![],
            },
        ],
        events: vec![
            UseEvent {
                surface_id: "board".into(),
                residue: "raw poultry protein".into(),
                raw_animal_food: true,
                ready_to_eat: false,
                moisture_minutes_added: 30,
                transfer_to: vec!["sponge".into()],
                cleanup: Some(Cleanup {
                    action: "spray and immediate wipe".into(),
                    shear_level: 1,
                    sanitizer: true,
                    contact_time_seconds: 10,
                    required_contact_seconds: 60,
                    kept_wet: false,
                    dried_minutes: 5,
                    airflow: true,
                }),
                safety_flags: vec![],
            },
            UseEvent {
                surface_id: "sponge".into(),
                residue: "raw poultry diluted residue".into(),
                raw_animal_food: true,
                ready_to_eat: false,
                moisture_minutes_added: 120,
                transfer_to: vec!["plate".into()],
                cleanup: None,
                safety_flags: vec![],
            },
            UseEvent {
                surface_id: "plate".into(),
                residue: "ready salad".into(),
                raw_animal_food: false,
                ready_to_eat: true,
                moisture_minutes_added: 0,
                transfer_to: vec![],
                cleanup: None,
                safety_flags: vec![],
            },
        ],
    }
}

pub fn write_sample_fixture(path: &Path) -> Result<()> {
    fs::create_dir_all(path)?;
    let plan = sample_plan();
    fs::write(
        path.join("surfaces.json"),
        serde_json::to_string_pretty(&plan.surfaces)?,
    )?;
    fs::write(
        path.join("events.json"),
        serde_json::to_string_pretty(&plan.events)?,
    )?;
    Ok(())
}

pub fn category_counts(report: &Report) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for a in &report.assessments {
        *counts.entry(format!("{:?}", a.band)).or_insert(0) += 1;
    }
    counts
}
