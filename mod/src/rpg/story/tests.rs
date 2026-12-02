use super::*;
use crate::rpg::quest::QuestLog;
use crate::rpg::world::planner::{PlanConfig, plan};
use crate::rpg::world::terrain::FakeTerrain;

fn saga_for(seed: u64) -> (WorldPlan, Saga) {
    let p = plan(seed, &mut FakeTerrain { seed }, &PlanConfig::default());
    let index = PlanIndex::build(&p);
    let s = Saga::of(&p, &index).expect("a story");
    (p, s)
}

#[test]
fn every_world_gets_a_whole_story() {
    for seed in [3u64, 11, 29, 41] {
        let (p, s) = saga_for(seed);
        assert_eq!(s, saga_for(seed).1, "the story isn't deterministic");
        assert!(p.citadel().is_some(), "seed {seed}: no citadel");
        let n = p.kingdoms.len();
        assert_eq!(s.lore.shards, n);
        // Hours of it: a prologue, a chapter a kingdom, the finale.
        assert!(s.steps.len() >= 12 + 3 * n, "seed {seed}: only {} steps", s.steps.len());
        let shards: Vec<_> = s.steps.iter().filter_map(|x| x.shard.clone()).collect();
        assert_eq!(shards.len(), n, "seed {seed}: a shard per kingdom");
        // It starts by meeting someone in the starter village and ends by going home.
        let first = &s.steps[0];
        assert!(matches!(first.objective, Objective::Meet { .. }));
        assert_eq!(first.giver.at.name, p.starter().unwrap().name);
        assert!(!first.begin.is_empty());
        assert!(matches!(s.steps.last().unwrap().objective, Objective::Meet { .. }));
        // Chapters only move forward.
        assert!(s.steps.windows(2).all(|w| w[0].chapter <= w[1].chapter));
        assert_eq!(s.chapters[0].label, "Prologue");
        assert!(s.chapters.iter().any(|c| c.title == TITLE));
        let mut keys = Vec::new();
        for (i, step) in s.steps.iter().enumerate() {
            let q = s.quest(i).unwrap();
            assert_eq!(Quest::from_bytes(&q.to_bytes()).unwrap(), q);
            match &step.objective {
                Objective::Meet { .. } => {
                    assert!(!step.speech.is_empty(), "seed {seed} step {i} ({}) says nothing", step.title);
                    assert!(!step.reply.is_empty());
                    assert!(!q.finishes_itself());
                }
                Objective::Gather { .. } => assert!(!step.speech.is_empty(), "a tribute is answered"),
                Objective::Slay { key, .. } => {
                    let foe = step.foe.as_ref().expect("a foe to slay");
                    assert_eq!(&foe.key, key);
                    assert!(!keys.contains(key), "seed {seed}: two foes share {key}");
                    keys.push(key.clone());
                    assert!(foe.health > 50.0 && !foe.taunt.is_empty());
                    assert!(!step.end.is_empty(), "a fight's end is told");
                    assert!(q.finishes_itself());
                    assert_eq!(s.foe(key).map(|(j, _)| j), Some(i));
                }
                Objective::Explore { .. } | Objective::Trial { .. } => assert!(q.finishes_itself()),
                o => panic!("unexpected story objective {o:?}"),
            }
            for page in &step.speech {
                assert!(page.len() <= 340, "seed {seed} step {i}: a page of {} chars", page.len());
                assert!(!page.contains('{'), "an unfilled blank: {page}");
            }
            assert!(!step.brief.contains('{') && !step.title.is_empty());
        }
        // One Hollow King, at the citadel's throne.
        let king: Vec<_> = s.steps.iter().filter_map(|x| x.foe.as_ref()).filter(|f| f.tier == Tier::King).collect();
        assert_eq!(king.len(), 1);
        let c = p.citadel().unwrap().pos;
        assert!(dist(king[0].at, c) < 30.0);
        // A Herald is met halfway in any world of two or more kingdoms, and flees.
        if n >= 2 {
            assert!(s.steps.iter().filter_map(|x| x.foe.as_ref()).any(|f| f.tier == Tier::Herald && f.flee_at.is_some()));
        }
    }
}

#[test]
fn older_worlds_end_in_their_farthest_delve() {
    let (mut p, _) = saga_for(11);
    p.pois.retain(|x| x.kind != PoiKind::Citadel);
    let index = PlanIndex::build(&p);
    let s = Saga::of(&p, &index).unwrap();
    assert!(s.lore.citadel.contains("Barrow"));
    let king = s.steps.iter().filter_map(|x| x.foe.as_ref()).find(|f| f.tier == Tier::King).unwrap();
    assert!(king.y.is_some(), "the king waits on the delve's floor");
}

#[test]
fn pages_break_at_sentences() {
    let long = "One two three. ".repeat(40);
    let p = pages(&format!("{long}\n\nA new thought."));
    assert!(p.len() >= 3);
    assert!(p.iter().all(|x| x.len() <= 300 && x.ends_with('.')));
    assert_eq!(p.last().unwrap(), "A new thought.");
}

#[test]
fn progress_roundtrips() {
    let prog = StoryProgress { started: true, step: 7, finished: false, chapter: "Chapter I: The Shard of Varn".into(), shards: vec!["Varn".into()] };
    assert_eq!(StoryProgress::from_bytes(&prog.to_bytes()).unwrap(), prog);
}

#[test]
fn the_story_has_its_own_place_in_the_log() {
    let (_, s) = saga_for(3);
    let mut log = QuestLog::default();
    log.accept_story(s.quest(0).unwrap());
    assert_eq!(log.pinned, Some(0));
    assert!(!log.full());
    let slay = s.steps.iter().position(|x| matches!(x.objective, Objective::Slay { .. })).unwrap();
    log.accept_story(s.quest(slay).unwrap());
    assert_eq!(log.active.len(), 1, "a new step replaces the old");
    let Objective::Slay { key, .. } = &s.steps[slay].objective else { unreachable!() };
    assert!(log.on_slain("someone else").is_empty());
    let a = log.on_slain(key);
    assert!(a[0].complete() && a[0].next.is_empty());
    assert_eq!(log.story().map(|(i, _)| i), Some(0));
    // Only story steps finish themselves; the giver can't take them in.
    assert!(log.turn_ins(s.steps[slay].giver.id).is_empty());
}
