use super::*;
use std::path::Path;

fn sample() -> Value {
    json!({
        "base":{"id":10000046,"name":"胡桃","element":"Pyro","level":90,"rarity":5,"fetter":10,"actived_constellation_num":1},
        "weapon":{"id":13501,"name":"护摩之杖","level":90,"affix_level":2},
        "selected_properties":[{"property_type":20,"final":"70.2%"},{"property_type":2000,"final":"34,210"}],
        "skills":[{"skill_id":1,"skill_type":1,"level":10},{"skill_id":2,"skill_type":2,"level":1}],
        "relics":[{"id":1,"name":"花","icon":"","level":20,"pos":1,"rarity":5,"set":{"name":"魔女"},
         "main_property":{"property_type":2,"value":"4,780"},
         "sub_property_list":[{"property_type":20,"value":"3.1%"},{"property_type":3,"value":"5.0%"}]}],
        "recommend_relic_property":{"recommend_properties":{"sub_property_list":[3]}}
    })
}
fn parse(value: Value) -> Character {
    serde_json::from_value(value).unwrap()
}

#[test]
fn converts_record_and_scores_recommended_stats() {
    let list = assemble(
        &[10000005, 10000046],
        vec![parse(sample())],
        &HashMap::from([("胡桃".into(), "image".into())]),
    )
    .unwrap();
    let a = &list[0];
    assert_eq!(a.summary.icon, "image");
    assert_eq!(a.properties[0].value, "34,210");
    assert_eq!(a.weapon.as_ref().unwrap().refinement, 2);
    assert_eq!(a.skills.len(), 1);
    assert_eq!(a.reliquaries[0].set_name, "魔女");
    assert!((a.total_score.unwrap() - 12.85).abs() < 1e-6);
    let mut raw = sample();
    raw["recommend_relic_property"] = Value::Null;
    let a = parse(raw).convert(&HashMap::new(), 0).unwrap();
    assert_eq!(a.total_score, None);
}

#[test]
fn handles_special_energy_and_crit_rules() {
    use record::score_stat;
    assert_eq!(score_stat(10000054, &[], 20, "10%"), Some(0.0));
    assert_eq!(score_stat(10000054, &[], 23, "10%"), Some(11.979));
    for id in [10000106, 10000114] {
        assert_eq!(score_stat(id, &[], 23, "10%"), Some(0.0));
    }
    assert!((score_stat(10000046, &[], 23, "10%").unwrap() - 2.3958).abs() < 1e-6);
    assert_eq!(score_stat(10000046, &[], 20, "bad"), None);
}

#[test]
fn incomplete_or_mixed_records_are_rejected() {
    for ids in [
        &[10000046, 10000002][..],
        &[10000002],
        &[10000046, 10000046],
        &[],
    ] {
        assert!(assemble(ids, vec![parse(sample())], &HashMap::new()).is_err());
    }
}

#[test]
fn snapshot_is_atomic_and_bound_to_game_account() {
    let db = Database::open(Path::new(":memory:")).unwrap();
    db.with_connection(|c| {
        c.execute_batch(
            "INSERT INTO users(aid) VALUES ('1');
        INSERT INTO game_accounts(uid,aid) VALUES ('100000001','1'),('100000002','1');",
        )
    })
    .unwrap();
    let one = parse(sample()).convert(&HashMap::new(), 123).unwrap();
    replace(&db, "100000001", std::slice::from_ref(&one)).unwrap();
    assert!(load_list(&db, "100000002").unwrap().is_empty());
    assert!(load_detail(&db, "100000002", one.summary.id).is_err());
    let mut changed = one.clone();
    changed.summary.level = 80;
    assert!(replace(&db, "100000001", &[changed.clone(), changed]).is_err());
    assert_eq!(load_list(&db, "100000001").unwrap()[0].level, 90);
    assert_eq!(
        load_detail(&db, "100000001", one.summary.id)
            .unwrap()
            .refreshed_at,
        123
    );
    db.with_connection(|c| c.execute_batch("DELETE FROM users"))
        .unwrap();
    assert!(load_list(&db, "100000001").unwrap().is_empty());
}

const PORTRAIT: &str =
    "https://uploadstatic.mihoyo.com/contentweb/20210222/2021022211015977352.png";

#[test]
fn portrait_is_independent_of_local_avatar_icon() {
    let mut raw = sample();
    raw["base"]["image"] = json!(PORTRAIT);
    let icons = HashMap::from([("胡桃".into(), "square-icon".into())]);
    let detail = parse(raw).convert(&icons, 123).unwrap();
    assert_eq!(detail.summary.icon, "square-icon");
    assert_eq!(detail.image, PORTRAIT);
    assert_eq!(json!(detail)["image"], PORTRAIT);
}

#[test]
fn missing_or_untrusted_portrait_does_not_block_refresh() {
    let icons = HashMap::from([("胡桃".into(), "square-icon".into())]);
    for image in [
        None,
        Some(Value::Null),
        Some(json!("")),
        Some(json!("http://uploadstatic.mihoyo.com/art.png")),
        Some(json!("https://uploadstatic.mihoyo.com.example.org/art.png")),
    ] {
        let mut raw = sample();
        if let Some(image) = image {
            raw["base"]["image"] = image;
        }
        let details = assemble(&[10000046], vec![parse(raw)], &icons).unwrap();
        assert_eq!(details[0].image, "");
    }
}

#[test]
fn legacy_snapshot_loads_and_refresh_persists_portrait() {
    let db = Database::open(Path::new(":memory:")).unwrap();
    let mut old = json!(parse(sample()).convert(&HashMap::new(), 123).unwrap());
    old.as_object_mut().unwrap().remove("image").unwrap();
    let legacy = old.to_string();
    assert_eq!(
        serde_json::from_str::<AvatarDetail>(&legacy).unwrap().image,
        ""
    );
    db.with_connection(|c| {
        c.execute_batch(
            "INSERT INTO users(aid) VALUES ('1');
            INSERT INTO game_accounts(uid,aid) VALUES ('100000001','1');",
        )?;
        c.execute(
            "INSERT INTO avatar_details(uid,avatar_id,ordinal,summary_json,detail_json)
             VALUES ('100000001',10000046,0,?1,?2)",
            params![old["summary"].to_string(), legacy],
        )
    })
    .unwrap();
    assert_eq!(load_detail(&db, "100000001", 10000046).unwrap().image, "");
    let mut raw = sample();
    raw["base"]["image"] = json!(PORTRAIT);
    let details = assemble(&[10000046], vec![parse(raw)], &HashMap::new()).unwrap();
    replace(&db, "100000001", &details).unwrap();
    assert_eq!(
        load_detail(&db, "100000001", 10000046).unwrap().image,
        PORTRAIT
    );
}

#[test]
fn relic_sub_property_times_survive_snapshot_without_inference() {
    let mut raw = sample();
    raw["relics"][0]["sub_property_list"][0]["times"] = json!(3);
    raw["relics"][0]["sub_property_list"][1]["times"] = json!(0);
    raw["relics"][0]["sub_property_list"]
        .as_array_mut()
        .unwrap()
        .push(json!({"property_type": 5, "value": "19"}));
    let details = assemble(&[10000046], vec![parse(raw)], &HashMap::new()).unwrap();
    let db = Database::open(Path::new(":memory:")).unwrap();
    db.with_connection(|c| {
        c.execute_batch(
            "INSERT INTO users(aid) VALUES ('1');
             INSERT INTO game_accounts(uid,aid) VALUES ('100000001','1');",
        )
    })
    .unwrap();
    replace(&db, "100000001", &details).unwrap();
    let stored = load_detail(&db, "100000001", 10000046).unwrap();
    let subs = &stored.reliquaries[0].sub_properties;
    assert_eq!(subs[0].times, Some(3));
    assert_eq!(subs[1].times, Some(0));
    assert_eq!(subs[2].times, None);
    assert_eq!(json!(subs[0])["times"], 3);
    assert_eq!(json!(subs[1])["times"], 0);
    assert!(json!(subs[2]).get("times").is_none());
}
