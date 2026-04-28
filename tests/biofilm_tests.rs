use biofilmussy::*;
use tempfile::tempdir;

#[test]
fn sample_identifies_sponge_as_top_reservoir() {
    let report = analyze(&sample_plan());
    assert_eq!(report.top_reservoirs[0].surface_id, "sponge");
    assert!(report.top_reservoirs[0].reservoir_score >= 5.0);
}

#[test]
fn premature_sanitizer_downgrades_action() {
    let report = analyze(&sample_plan());
    let board = report
        .assessments
        .iter()
        .find(|a| a.surface_id == "board")
        .unwrap();
    assert!(board.rationales.iter().any(|r| r.contains("wiped early")));
    assert!(matches!(
        board.band,
        EcologyBand::SanitizeNow | EcologyBand::ReplaceOrRetire
    ));
}

#[test]
fn transfer_path_flags_raw_to_ready_chain() {
    let report = analyze(&sample_plan());
    assert!(report
        .transfer_warnings
        .iter()
        .any(|w| w.source.contains("Sponge") || w.source.contains("sponge")));
    assert!(report
        .transfer_warnings
        .iter()
        .any(|w| w.destination.contains("plate") || w.destination.contains("Plate")));
}

#[test]
fn drying_pressure_reduces_reservoir_score() {
    let mut plan = sample_plan();
    let sponge = plan.surfaces.iter_mut().find(|s| s.id == "sponge").unwrap();
    sponge.moisture.drying_speed = DryingSpeed::Fast;
    sponge.moisture.ventilation = true;
    sponge.moisture.standing_water = false;
    sponge.moisture.observed_damp_minutes = 5;
    plan.events
        .iter_mut()
        .filter(|e| e.surface_id == "sponge")
        .for_each(|e| {
            e.cleanup = Some(Cleanup {
                action: "squeeze and air dry".into(),
                shear_level: 2,
                sanitizer: false,
                contact_time_seconds: 0,
                required_contact_seconds: 0,
                kept_wet: false,
                dried_minutes: 180,
                airflow: true,
            })
        });
    let report = analyze(&plan);
    let sponge_assessment = report
        .assessments
        .iter()
        .find(|a| a.surface_id == "sponge")
        .unwrap();
    assert!(
        sponge_assessment.reservoir_score < 5.5,
        "reservoir score was {}",
        sponge_assessment.reservoir_score
    );
}

#[test]
fn valid_sanitizer_requires_contact_time_and_material_compatibility() {
    let mut plan = sample_plan();
    let event = plan
        .events
        .iter_mut()
        .find(|e| e.surface_id == "board")
        .unwrap();
    event.cleanup = Some(Cleanup {
        action: "wash then food-safe sanitizer".into(),
        shear_level: 4,
        sanitizer: true,
        contact_time_seconds: 90,
        required_contact_seconds: 60,
        kept_wet: true,
        dried_minutes: 90,
        airflow: true,
    });
    let report = analyze(&plan);
    let board = report
        .assessments
        .iter()
        .find(|a| a.surface_id == "board")
        .unwrap();
    assert!(board
        .rationales
        .iter()
        .any(|r| r.contains("dwell time was satisfied")));
}

#[test]
fn safety_flags_route_to_authoritative_guidance() {
    let mut plan = sample_plan();
    plan.events[0].safety_flags.push("flood".into());
    let report = analyze(&plan);
    assert!(report
        .safety_notices
        .iter()
        .any(|n| n.guidance.contains("public-health")));
    assert!(report
        .assessments
        .iter()
        .any(|a| matches!(a.band, EcologyBand::SafetyEscalation)));
}

#[test]
fn markdown_report_contains_required_sections() {
    let md = render_markdown(&analyze(&sample_plan()));
    assert!(md.contains("Surface Ecology Board"));
    assert!(md.contains("Contact-Time Checklist"));
    assert!(md.contains("Transfer-Path Warnings"));
    assert!(md.contains("Habit Fixtures"));
}

#[test]
fn fixture_round_trip_loads_directory_files() {
    let dir = tempdir().unwrap();
    write_sample_fixture(dir.path()).unwrap();
    let plan = load_plan(dir.path()).unwrap();
    assert_eq!(plan.surfaces.len(), 3);
    assert_eq!(plan.events.len(), 3);
}

#[test]
fn category_counts_include_sanitize_now() {
    let counts = category_counts(&analyze(&sample_plan()));
    assert!(counts
        .keys()
        .any(|k| k == "SanitizeNow" || k == "ReplaceOrRetire"));
}

#[test]
fn low_risk_smooth_dry_surface_is_transient_or_residue_prone() {
    let plan = KitchenPlan {
        surfaces: vec![Surface {
            id: "counter".into(),
            name: "Dry crumb counter".into(),
            object_type: "counter".into(),
            material: "sealed stone".into(),
            roughness: Roughness::Smooth,
            food_contact: true,
            dishwasher_safe: false,
            heat_safe: false,
            sanitizer_safe: true,
            moisture: MoistureState {
                drying_speed: DryingSpeed::Fast,
                enclosed: false,
                ventilation: true,
                standing_water: false,
                observed_damp_minutes: 0,
            },
            contacts: vec![],
        }],
        events: vec![UseEvent {
            surface_id: "counter".into(),
            residue: "crumbs".into(),
            raw_animal_food: false,
            ready_to_eat: false,
            moisture_minutes_added: 0,
            transfer_to: vec![],
            cleanup: Some(Cleanup {
                action: "dry wipe".into(),
                shear_level: 1,
                sanitizer: false,
                contact_time_seconds: 0,
                required_contact_seconds: 0,
                kept_wet: false,
                dried_minutes: 120,
                airflow: true,
            }),
            safety_flags: vec![],
        }],
    };
    let report = analyze(&plan);
    assert!(matches!(
        report.assessments[0].band,
        EcologyBand::Transient | EcologyBand::ResidueProne
    ));
}
